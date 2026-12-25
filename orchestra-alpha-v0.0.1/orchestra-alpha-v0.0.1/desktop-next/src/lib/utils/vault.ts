// SPDX-License-Identifier: Apache-2.0
// Synthetic-credential lease & replay-protection reference engine (Track F / CONT-10).
// Security invariants:
// - Models and frontend views receive ONLY opaque `cred://` reference handles, never raw secrets.
// - Every lease is short-lived, revocable, scoped to an action, and protected against nonce replay.

export interface SyntheticCredentialMeta {
  handle: string;
  label: string;
  scope: string;
  kind: 'api_key' | 'ssh_key' | 'note';
  synthetic: true;
}

export interface ScopedLease {
  leaseId: string;
  handle: string;
  actionScope: string;
  nonce: string;
  issuedAtMs: number;
  expiresAtMs: number;
  revoked: boolean;
}

export class SyntheticVaultBroker {
  private readonly meta = new Map<string, SyntheticCredentialMeta>();
  private readonly leases = new Map<string, ScopedLease>();
  private readonly usedNonces = new Set<string>();

  registerSynthetic(label: string, scope: string, kind: SyntheticCredentialMeta['kind']): SyntheticCredentialMeta {
    const id = label.toLowerCase().replace(/[^a-z0-9_-]+/g, '-').replace(/^-|-$/g, '') || 'cred';
    const handle = `cred://synthetic/${id}`;
    const entry: SyntheticCredentialMeta = { handle, label, scope, kind, synthetic: true };
    this.meta.set(handle, entry);
    return entry;
  }

  listMetadata(): SyntheticCredentialMeta[] {
    return Array.from(this.meta.values());
  }

  issueLease(handle: string, actionScope: string, ttlMs: number, nowMs = Date.now()): ScopedLease {
    const entry = this.meta.get(handle);
    if (!entry) throw new Error(`Unknown credential handle: ${handle}`);
    if (ttlMs <= 0 || ttlMs > 5 * 60 * 1000) {
      throw new Error('Lease TTL must be between 1ms and 5 minutes');
    }
    if (entry.scope !== actionScope) {
      throw new Error(`Scope mismatch: handle scoped to '${entry.scope}', requested '${actionScope}'`);
    }
    const nonce = `n-${nowMs.toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
    const lease: ScopedLease = {
      leaseId: `lease-${nowMs.toString(36)}-${this.leases.size + 1}`,
      handle,
      actionScope,
      nonce,
      issuedAtMs: nowMs,
      expiresAtMs: nowMs + ttlMs,
      revoked: false
    };
    this.leases.set(lease.leaseId, lease);
    return lease;
  }

  revokeLease(leaseId: string): boolean {
    const lease = this.leases.get(leaseId);
    if (!lease) return false;
    lease.revoked = true;
    return true;
  }

  authorizeUse(leaseId: string, actionScope: string, nonce: string, nowMs = Date.now()): { ok: true } | { ok: false; reason: string } {
    const lease = this.leases.get(leaseId);
    if (!lease) return { ok: false, reason: 'unknown lease' };
    if (lease.revoked) return { ok: false, reason: 'lease revoked' };
    if (nowMs > lease.expiresAtMs) return { ok: false, reason: 'lease expired' };
    if (lease.actionScope !== actionScope) return { ok: false, reason: 'scope mismatch' };
    if (lease.nonce !== nonce) return { ok: false, reason: 'invalid nonce' };
    if (this.usedNonces.has(nonce)) return { ok: false, reason: 'replay detected' };
    this.usedNonces.add(nonce);
    return { ok: true };
  }
}
