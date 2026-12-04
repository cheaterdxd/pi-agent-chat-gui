// Compare pinned release-test measurements; never compare these to GUI/GPU FPS.
import fs from 'node:fs';
import crypto from 'node:crypto';

const [beforePath, afterPath, outputPath] = process.argv.slice(2);
if (!beforePath || !afterPath) throw new Error('Usage: node scripts/compare-transcript-performance.mjs before.json after.json [output.json]');
const read = file => JSON.parse(fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, ''));
const before = read(beforePath), after = read(afterPath);
const require = (condition, message) => { if (!condition) throw new Error(message); };
const fixture = run => JSON.stringify([
  run.schemaVersion, run.messageCount, run.messageUtf8BytesBeforeStream, run.toolCount,
  run.toolOutputUtf8Bytes, run.toolState, run.viewportPoints, run.narrowViewportPoints,
  ...['cold', 'warm', 'navigation', 'streaming', 'narrowReflow'].map(key => run[key].frames),
]);
for (const report of [before, after]) {
  require(report.schemaVersion === 1 && report.runs.length > 0, 'Invalid report or empty runs.');
  require(report.noPiOrModelCalls === true, 'Unexpected PI/model scope.');
  const bytes = fs.readFileSync(report.executable);
  require(bytes.length === report.sizeBytes, `Test-executable size mismatch: ${report.label}`);
  require(crypto.createHash('sha256').update(bytes).digest('hex') === report.sha256, `Test-executable hash mismatch: ${report.label}`);
  for (const run of report.runs) require(fixture(run) === fixture(before.runs[0]), 'Fixtures/sample counts differ.');
}
const harness = report => report.sourceAtInvocation.find(item => item.path === 'src/app/transcript/tests/performance.rs')?.sha256;
require(harness(before) && harness(before) === harness(after), 'Measurement harness differs.');
require(JSON.stringify(before.hardware) === JSON.stringify(after.hardware), 'Hardware/OS metadata differ.');
const median = values => { const sorted = [...values].sort((a, b) => a - b); const n = sorted.length; return n % 2 ? sorted[n >> 1] : (sorted[n / 2 - 1] + sorted[n / 2]) / 2; };
const range = values => ({median: median(values), min: Math.min(...values), max: Math.max(...values)});
const mib = bytes => bytes / 1_048_576;
const metrics = {
  coldFrameMaxMs: run => run.cold.frameWallMsMax,
  warmFrameP50Ms: run => run.warm.frameWallMsP50,
  warmFrameP95Ms: run => run.warm.frameWallMsP95,
  warmWorstFrameMs: run => run.warm.frameWallMsMax,
  navigationFrameP95Ms: run => run.navigation.frameWallMsP95,
  streamingFrameP95Ms: run => run.streaming.frameWallMsP95,
  warmProcessCpu24FramesMs: run => run.warm.processCpuMs,
  navigationProcessCpu24FramesMs: run => run.navigation.processCpuMs,
  streamingProcessCpu24FramesMs: run => run.streaming.processCpuMs,
  workingSetAfterWarmMiB: run => mib(run.warm.memoryAfter.workingSetBytes),
  coldPeakWorkingSetMiB: run => mib(run.cold.memoryAfter.peakWorkingSetBytes),
  narrowReflowFrameMaxMs: run => run.narrowReflow.frameWallMsMax,
  processPeakWorkingSetMiB: run => mib(run.narrowReflow.memoryAfter.peakWorkingSetBytes),
};
const result = {
  schemaVersion: 1,
  scope: 'Synthetic headless release-test CPU/layout; not native FPS, startup, GPU, input-to-photon or real PI.',
  statistic: 'Median/range across runs; harness frame P50 is the upper median of 24 samples. P95 is nearest rank; maxima retained, including cold/reclamation spikes.',
  before: {path: beforePath, executableSha256: before.sha256, runs: before.runs.length},
  after: {path: afterPath, executableSha256: after.sha256, runs: after.runs.length},
  identicalHarnessSha256: harness(before), hardware: before.hardware,
  fixture: before.runs[0] && {messageCount: before.runs[0].messageCount, messageUtf8Bytes: before.runs[0].messageUtf8BytesBeforeStream, toolCount: before.runs[0].toolCount, toolOutputUtf8Bytes: before.runs[0].toolOutputUtf8Bytes, toolState: before.runs[0].toolState},
  metrics: Object.fromEntries(Object.entries(metrics).map(([name, get]) => [name, {before: range(before.runs.map(get)), after: range(after.runs.map(get))}])),
};
if (outputPath) fs.writeFileSync(outputPath, `${JSON.stringify(result, null, 2)}\n`);
console.log(JSON.stringify(result, null, 2));
