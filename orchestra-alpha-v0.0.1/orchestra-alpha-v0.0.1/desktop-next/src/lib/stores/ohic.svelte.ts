// SPDX-License-Identifier: Apache-2.0
// V18 Reactive Hierarchical Intelligence Store (OPIC + 7-Level OHIC)

import {
  omegaOhicRun,
  type IntelligenceProfileId,
  type OhicMissionReport
} from '../services/backend';

const OHIC_CONFIG_KEY = 'orchestra.v18.ohic.config.v1';

export interface OhicUserConfig {
  profile: IntelligenceProfileId;
  maxConcurrentWorkers: number;
  strategicModel: string;
  workerModel: string;
  allowEscalation: boolean;
  strictOffline: boolean;
  liveOllama: boolean;
}

const DEFAULT_OHIC_CONFIG: OhicUserConfig = {
  profile: 'BALANCED',
  maxConcurrentWorkers: 2,
  strategicModel: 'qwen2.5-coder:3b',
  workerModel: 'qwen2.5-coder:1.5b',
  allowEscalation: true,
  strictOffline: false,
  liveOllama: false
};

function loadConfig(): OhicUserConfig {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_OHIC_CONFIG };
  try {
    const raw = localStorage.getItem(OHIC_CONFIG_KEY);
    if (!raw) return { ...DEFAULT_OHIC_CONFIG };
    const parsed = JSON.parse(raw) as Partial<OhicUserConfig>;
    return {
      ...DEFAULT_OHIC_CONFIG,
      ...parsed,
      maxConcurrentWorkers: Math.max(1, Math.min(4, Number(parsed.maxConcurrentWorkers ?? 2)))
    };
  } catch {
    return { ...DEFAULT_OHIC_CONFIG };
  }
}

class OhicStore {
  config = $state<OhicUserConfig>(loadConfig());
  activeMission = $state<OhicMissionReport | null>(null);
  missionHistory = $state<OhicMissionReport[]>([]);
  running = $state(false);
  paused = $state(false);
  lastError = $state('');

  updateConfig(patch: Partial<OhicUserConfig>) {
    this.config = {
      ...this.config,
      ...patch,
      maxConcurrentWorkers: Math.max(
        1,
        Math.min(4, Number(patch.maxConcurrentWorkers ?? this.config.maxConcurrentWorkers))
      )
    };
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(OHIC_CONFIG_KEY, JSON.stringify(this.config));
      } catch {
        // Ignore storage quota errors
      }
    }
  }

  async launchMission(prompt: string, overrides?: Partial<OhicUserConfig>): Promise<OhicMissionReport | null> {
    const clean = prompt.trim();
    if (!clean) return null;
    this.running = true;
    this.paused = false;
    this.lastError = '';
    try {
      const report = await omegaOhicRun({
        prompt: clean,
        profile: overrides?.profile ?? this.config.profile,
        strict_offline: overrides?.strictOffline ?? this.config.strictOffline,
        live_ollama: overrides?.liveOllama ?? this.config.liveOllama,
        requested_concurrency: overrides?.maxConcurrentWorkers ?? this.config.maxConcurrentWorkers
      });
      this.activeMission = report;
      this.missionHistory = [report, ...this.missionHistory].slice(0, 12);
      return report;
    } catch (e) {
      this.lastError = e instanceof Error ? e.message : String(e);
      return null;
    } finally {
      this.running = false;
    }
  }

  togglePause() {
    this.paused = !this.paused;
  }

  cancelActiveMission() {
    this.running = false;
    this.paused = false;
    if (this.activeMission) {
      this.activeMission = {
        ...this.activeMission,
        status: 'CANCELLED'
      };
    }
  }
}

export const ohicStore = new OhicStore();
