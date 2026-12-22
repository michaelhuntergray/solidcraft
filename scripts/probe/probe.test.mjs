// lang-reason: Node.js tests the probe with a fake stdio MCP server.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const fake = `#!/usr/bin/env node
let buffer='', count=0, measures=0;
const mode=process.env.FAKE_MODE;
function send(id,result){process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\\n')}
process.stdin.on('data',chunk=>{buffer+=chunk;let i;while((i=buffer.indexOf('\\n'))>=0){const line=buffer.slice(0,i);buffer=buffer.slice(i+1);const q=JSON.parse(line);if(!q.id)continue;
if(q.method==='initialize'){send(q.id,{});continue}
const name=q.params.name,a=q.params.arguments;
if(name==='find_commands'){send(q.id,{content:[{text:JSON.stringify({matches:mode==='missing-command'?[]:[{id:a.query}]})}]});continue}
if(name==='body_topology'){send(q.id,{content:[{text:JSON.stringify({edges:[{index:16,name:'F4:inner(a)|F4:inner(b)',mid:[40,2,2]}]})}]});continue}
if(name==='measure'){measures++;send(q.id,{content:[{text:JSON.stringify({total:{volume_mm3:measures===1?3392:3532}})}]});continue}
count++;
if(count===2&&mode==='exit')process.exit(2);
if(count===2&&mode==='hang')continue;
if(count===2&&mode==='rpc-error'){process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:q.id,error:{code:-1,message:'bad'}})+'\\n');continue}
if(count===2&&mode==='bad-json'){send(q.id,{content:[{text:'{bad'}]});continue}
if(count===2&&mode==='empty'){send(q.id,{content:[]});continue}
if(count===2&&mode==='tool-error'){send(q.id,{isError:true,content:[{text:'refused'}]});continue}
if(count===2&&mode==='ok-false'){send(q.id,{content:[{text:'{"ok":false,"error":"refused"}'}]});continue}
const value=name==='batch'?{ok:true,completed:a.commands.length,results:a.commands.map((s,j)=>({feature:j+1,changed_bodies:[a.commands.length===3?'Body3':'Body2']}))}:{feature:count,changed_bodies:[a.id==='solid.shell'?'Body2':'Body1']};
send(q.id,{content:[{text:JSON.stringify(value)}]});
}});
`;
function run(mode){
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'sc-probe-')),cli=path.join(dir,'fake.mjs'),output=path.join(dir,'probe.json');
 fs.writeFileSync(cli,fake);fs.chmodSync(cli,0o755);
 const result=spawnSync(process.execPath,['scripts/probe/probe.mjs'],{cwd:path.resolve('.'),encoding:'utf8',timeout:5000,env:{...process.env,SOLIDCRAFT_CLI:cli,PROBE_OUTPUT:output,FAKE_MODE:mode,PROBE_TIMEOUT_MS:'100'}});
 return {result,output};
}
test('positive results need real success fields',()=>{const {result,output}=run('good');assert.equal(result.status,0,result.stderr);const data=JSON.parse(fs.readFileSync(output));for(const key of ['draft','fillet','undercut'])assert.equal(data[key].result,'yes')});
for(const mode of ['rpc-error','tool-error','ok-false','bad-json','empty'])test(`${mode} cannot say yes`,()=>{const {result,output}=run(mode);assert.equal(result.status,0,result.stderr);const data=JSON.parse(fs.readFileSync(output));assert.notEqual(data.draft.result,'yes');assert.ok(data.draft.error)});
for(const mode of ['missing-command','exit','hang'])test(`${mode} fails without stale output`,()=>{const {result,output}=run(mode);assert.notEqual(result.status,0);assert.equal(fs.existsSync(output),false)});
