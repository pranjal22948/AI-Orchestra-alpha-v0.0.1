import { describe, expect, it } from 'vitest';
import { SyntheticVaultBroker } from '../src/lib/utils/vault';

describe('SyntheticVaultBroker (CONT-10)', () => {
  it('issues scoped opaque handle and authorizes single-use valid lease', () => {
    const vault = new SyntheticVaultBroker();
    const meta = vault.registerSynthetic('Test Local API', 'ollama:local', 'api_key');
    expect(meta.handle).toBe('cred://synthetic/test-local-api');
    expect(meta.synthetic).toBe(true);

    const lease = vault.issueLease(meta.handle, 'ollama:local', 30_000, 1000);
    expect(vault.authorizeUse(lease.leaseId, 'ollama:local', lease.nonce, 2000)).toEqual({ ok: true });
    // Replay must fail closed
    const replay = vault.authorizeUse(lease.leaseId, 'ollama:local', lease.nonce, 2001);
    expect(replay.ok).toBe(false);
  });

  it('rejects expired leases, revoked leases, and scope escalation', () => {
    const vault = new SyntheticVaultBroker();
    const meta = vault.registerSynthetic('Repo Token', 'git:read', 'api_key');

    expect(() => vault.issueLease(meta.handle, 'git:push', 10_000, 1000)).toThrow();
    expect(() => vault.issueLease(meta.handle, 'git:read', 60 * 60 * 1000, 1000)).toThrow();

    const lease1 = vault.issueLease(meta.handle, 'git:read', 5000, 1000);
    expect(vault.authorizeUse(lease1.leaseId, 'git:read', lease1.nonce, 7000).ok).toBe(false);

    const lease2 = vault.issueLease(meta.handle, 'git:read', 5000, 1000);
    expect(vault.revokeLease(lease2.leaseId)).toBe(true);
    expect(vault.authorizeUse(lease2.leaseId, 'git:read', lease2.nonce, 2000).ok).toBe(false);
  });
});
