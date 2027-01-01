import { describe, expect, it } from 'vitest';
import {
  omegaJarvisVoiceStatus,
  omegaOhicModels,
  omegaOhicRun,
  omegaOpicCompile
} from '../src/lib/services/backend';

describe('V18 OPIC & OHIC Hierarchical Intelligence IPC Bridge', () => {
  it('compiles prompts with complexity classification in preview mode', async () => {
    const simple = await omegaOpicCompile('hello');
    expect(simple.complexity).toBe('SIMPLE');

    const agentic = await omegaOpicCompile(
      'Research and compare Rust async runtimes and verify security boundaries'
    );
    expect(agentic.complexity).toBe('AGENTIC');
  });

  it('runs OHIC mission returning topology events and lists all 8 specialist departments', async () => {
    const report = await omegaOhicRun({
      prompt: 'Audit security boundaries and verify memory',
      profile: 'BALANCED',
      requested_concurrency: 2
    });
    expect(report.governor_admitted).toBe(true);
    expect(report.status).toBe('SIMULATED_TEST_ONLY');
    expect(report.verification.passed).toBe(false);
    expect(report.topology_events.length).toBeGreaterThanOrEqual(4);

    const models = await omegaOhicModels();
    expect(Array.isArray(models.departments)).toBe(true);
    expect((models.departments as string[]).length).toBe(8);

    const voice = await omegaJarvisVoiceStatus();
    expect(voice.full_length_streamed_tts).toBe(true);
  });
});
