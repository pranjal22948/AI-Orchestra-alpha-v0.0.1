// SPDX-License-Identifier: Apache-2.0
// AI Orchestra Omega Infinity — V17.3 Cinematic JARVIS Presets & Runtime States

export type JarvisVisualPresetId =
  | 'cinematic-jarvis'
  | 'holographic-core'
  | 'liquid-intelligence'
  | 'neural-sphere'
  | 'aurora-orb'
  | 'quantum-rings'
  | 'minimal-voice'
  | 'midnight-amoled'
  | 'cosmic-intelligence'
  | 'orchestra-omega';

export type JarvisRuntimeState =
  | 'IDLE'
  | 'LISTENING'
  | 'PROCESSING'
  | 'RESEARCHING'
  | 'EXECUTING'
  | 'SPEAKING'
  | 'INTERRUPTED'
  | 'OFFLINE'
  | 'ERROR';

export interface JarvisPresetConfig {
  id: JarvisVisualPresetId;
  name: string;
  primary: string;
  secondary: string;
  glow: string;
  ringCount: number;
  nodeCount: number;
  connectNodes: boolean;
}

export const JARVIS_PRESETS: Record<JarvisVisualPresetId, JarvisPresetConfig> = {
  'cinematic-jarvis': {
    id: 'cinematic-jarvis',
    name: 'Cinematic JARVIS',
    primary: '#38bdf8',
    secondary: '#fbbf24',
    glow: 'rgba(56, 189, 248, 0.45)',
    ringCount: 3,
    nodeCount: 44,
    connectNodes: true
  },
  'holographic-core': {
    id: 'holographic-core',
    name: 'Holographic Core',
    primary: '#22d3ee',
    secondary: '#818cf8',
    glow: 'rgba(34, 211, 238, 0.45)',
    ringCount: 4,
    nodeCount: 52,
    connectNodes: true
  },
  'liquid-intelligence': {
    id: 'liquid-intelligence',
    name: 'Liquid Intelligence',
    primary: '#c084fc',
    secondary: '#f472b6',
    glow: 'rgba(192, 132, 252, 0.5)',
    ringCount: 2,
    nodeCount: 32,
    connectNodes: false
  },
  'neural-sphere': {
    id: 'neural-sphere',
    name: 'Neural Sphere',
    primary: '#34d399',
    secondary: '#06b6d4',
    glow: 'rgba(52, 211, 153, 0.45)',
    ringCount: 2,
    nodeCount: 60,
    connectNodes: true
  },
  'aurora-orb': {
    id: 'aurora-orb',
    name: 'Aurora Orb',
    primary: '#2dd4bf',
    secondary: '#60a5fa',
    glow: 'rgba(45, 212, 191, 0.45)',
    ringCount: 2,
    nodeCount: 36,
    connectNodes: false
  },
  'quantum-rings': {
    id: 'quantum-rings',
    name: 'Quantum Rings',
    primary: '#818cf8',
    secondary: '#38bdf8',
    glow: 'rgba(129, 140, 248, 0.5)',
    ringCount: 5,
    nodeCount: 28,
    connectNodes: false
  },
  'minimal-voice': {
    id: 'minimal-voice',
    name: 'Minimal Voice',
    primary: '#e2e8f0',
    secondary: '#94a3b8',
    glow: 'rgba(226, 232, 240, 0.3)',
    ringCount: 1,
    nodeCount: 0,
    connectNodes: false
  },
  'midnight-amoled': {
    id: 'midnight-amoled',
    name: 'Midnight AMOLED',
    primary: '#c084fc',
    secondary: '#4ade80',
    glow: 'rgba(192, 132, 252, 0.55)',
    ringCount: 3,
    nodeCount: 40,
    connectNodes: true
  },
  'cosmic-intelligence': {
    id: 'cosmic-intelligence',
    name: 'Cosmic Intelligence',
    primary: '#f43f5e',
    secondary: '#6366f1',
    glow: 'rgba(244, 63, 94, 0.45)',
    ringCount: 3,
    nodeCount: 56,
    connectNodes: true
  },
  'orchestra-omega': {
    id: 'orchestra-omega',
    name: 'Orchestra Omega',
    primary: '#a78bfa',
    secondary: '#06b6d4',
    glow: 'rgba(167, 139, 250, 0.5)',
    ringCount: 3,
    nodeCount: 48,
    connectNodes: true
  }
};

export const JARVIS_PRESET_LIST: JarvisPresetConfig[] = Object.values(JARVIS_PRESETS);
