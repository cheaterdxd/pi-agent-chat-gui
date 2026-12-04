import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import assert from 'node:assert/strict';

const [packageDirectory, reportFile] = process.argv.slice(2);
if (!packageDirectory || !reportFile) throw new Error('Supply installed PI package directory and fresh report path.');
if (fs.existsSync(reportFile)) throw new Error('Report exists; choose a fresh path.');
const pkg = JSON.parse(fs.readFileSync(path.join(packageDirectory, 'package.json'), 'utf8'));
const files = ['package.json','dist/bundle/cli.js','dist/modes/rpc/rpc-types.d.ts','dist/modes/rpc/rpc-mode.js','dist/core/agent-session.js','docs/rpc-commands.md','docs/cli.md'];
const source = Object.fromEntries(files.map(file => [file,fs.readFileSync(path.join(packageDirectory,file))]));
const commands = [...source['dist/modes/rpc/rpc-types.d.ts'].toString().split('export type RpcCommand = ')[1].split('/** A command available')[0].matchAll(/type: "([a-z_]+)"/g)].map(m => m[1]);
assert(commands.includes('clear_queue') && !commands.includes('edit_queue') && !commands.includes('delete_queued_message'));
const root = fs.mkdtempSync(path.resolve('.local/queue-capabilities-'));
const args = [path.join(packageDirectory,pkg.bin.pi),'--mode','rpc','--agent-dir',path.join(root,'agent'),'--no-session','--offline','--no-approve','--no-extensions','--no-mcp','--no-skills','--no-prompt-templates','--no-context-files','--no-tools'];
const child = spawn(process.execPath,args,{cwd:root,stdio:['pipe','pipe','pipe'],windowsHide:true,env:{...process.env,PI_OFFLINE:'1'}});
const exit = once(child,'exit');
const pending = new Map();
const events = [];
const responses = [];
let serial = 0, buffer = '', stderrBytes = 0;
child.stderr.on('data', chunk => {stderrBytes += chunk.length;});
child.stdout.setEncoding('utf8');
child.stdout.on('data', chunk => {
  buffer += chunk;
  assert(buffer.length < 1024*1024, 'Bounded RPC buffer exceeded.');
  let end;
  while ((end = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0,end); buffer = buffer.slice(end+1);
    if (!line.trim()) continue;
    const record = JSON.parse(line);
    if (record.type === 'response') {
      const request = pending.get(record.id);
      if (request) { pending.delete(record.id); clearTimeout(request.timer); request.resolve(record); }
    } else {
      assert(!['agent_start','tool_execution_start'].includes(record.type), 'Unexpected model/tool lifecycle.');
      if (record.type === 'queue_update') events.push(record);
    }
  }
});
function request(type, fields={}) {
  const id = `capability-${++serial}`;
  return new Promise((resolve,reject) => {
    const timer = setTimeout(() => {pending.delete(id);reject(new Error(`RPC safeguard exceeded: ${type}`));},10000);
    pending.set(id,{resolve,reject,timer});
    child.stdin.write(JSON.stringify({id,type,...fields})+'\n');
  });
}
let result;
try {
  const initial = await request('get_state'); assert(initial.success);
  for (const [type,message] of [['steer','Duplicate 😀'],['steer','Duplicate 😀'],['follow_up','Afterwards\r\n  exact']]) {
    const response = await request(type,{message});
    assert(response.success && response.data.disposition === 'queued');
    responses.push({command:type,disposition:response.data.disposition});
  }
  assert.deepEqual(events.at(-1).steering,['Duplicate 😀','Duplicate 😀']);
  assert.deepEqual(events.at(-1).followUp,['Afterwards\r\n  exact']);
  assert(events.every(e => e.steering.every(v => typeof v === 'string') && e.followUp.every(v => typeof v === 'string')));
  for (const type of ['edit_queue','delete_queued_message']) {
    const response = await request(type,{index:0,message:'Must not replace anything'});
    assert(!response.success && response.error === `Unknown command: ${type}`);
    responses.push({command:type,success:false,error:response.error});
  }
  const before = await request('get_state'); assert.equal(before.data.pendingMessageCount,3);
  const cleared = await request('clear_queue'); assert(cleared.success);
  assert.deepEqual(cleared.data,{steering:['Duplicate 😀','Duplicate 😀'],followUp:['Afterwards\r\n  exact']});
  const after = await request('get_state'); assert.equal(after.data.pendingMessageCount,0);
  assert.equal(after.data.isStreaming,false);
  result = {status:'passed',checkedAt:new Date().toISOString(),packageVersion:pkg.version,packageDirectory,isolatedRoot:root,scope:'Real installed PI RPC, idle queues only; offline, isolated agent-dir/cwd, no prompt/model/tool run or user config mutation. Delivery races are source-reviewed, not dynamically executed.',commands,sourceHashes:files.map(file=>({file,sha256:crypto.createHash('sha256').update(source[file]).digest('hex')})),queueEvents:events,responses,clearResponse:cleared.data,pendingBefore:before.data.pendingMessageCount,pendingAfter:after.data.pendingMessageCount,steeringMode:after.data.steeringMode,followUpMode:after.data.followUpMode,perItemMutationSupported:false,itemIdentityReported:false,modelOrToolRunObserved:false,stderrBytes};
} finally {
  child.stdin.end();
  const deadline = setTimeout(() => { console.error(`PI did not close after stdin EOF; PID ${child.pid} was not killed.`); process.exitCode=1; },10000);
  deadline.unref();
  const [exitCode,signal] = await exit;
  clearTimeout(deadline);
  if (result) {result.exitCode=exitCode; result.signal=signal; assert.equal(exitCode,0);}
}
fs.writeFileSync(reportFile,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
console.log(JSON.stringify({report:reportFile,status:result.status,packageVersion:pkg.version,commands:commands.length,pendingBefore:result.pendingBefore,pendingAfter:result.pendingAfter,exitCode:result.exitCode,perItemMutationSupported:false}));
