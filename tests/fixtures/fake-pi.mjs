// Offline integration fixture. Does not use PI, credentials, a model API or the network.
import readline from 'node:readline';
import {spawn} from 'node:child_process';
import {writeFileSync} from 'node:fs';
const arg = name => {const i=process.argv.indexOf(name); return i<0 ? undefined : process.argv[i+1];};
const mode=arg('--fixture-case') ?? 'normal';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
let steering=[], followUp=[], streaming=false;
let modelId='offline', thinkingLevel='off';
let toolRounds=0;
const toolHistory=[
 {role:'assistant',content:[{type:'text',text:'Synthetic saved tool history.'},
  {type:'toolCall',id:'saved-read',name:'read',arguments:{path:'D:/dự án/ghi chú 😀.txt'}},
  {type:'toolCall',id:'saved-error',name:'bash',arguments:{command:'synthetic --fail'}},
  {type:'toolCall',id:'saved-missing',name:'read',arguments:{path:'missing-result.txt'}},
  {type:'toolCall',id:'saved-image',name:'custom_image',arguments:{query:'Ảnh mô phỏng'}}]},
 {role:'toolResult',toolCallId:'saved-read',content:[{type:'text',text:'Saved result 😀\r\n  exact\n'}],isError:false,durationMs:0},
 {role:'toolResult',toolCallId:'saved-error',content:[{type:'text',text:'Synthetic error: command denied'}],isError:true},
 {role:'toolResult',toolCallId:'saved-image',content:[{type:'image',data:'synthetic-not-decoded'}],isError:false,durationMs:8},
 {role:'toolResult',toolCallId:'saved-orphan',toolName:'custom',content:[{type:'text',text:'Saved orphan result'}],isError:false},
];
if(mode==='descendant') {
 const child=spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{stdio:['ignore','inherit','inherit'],windowsHide:true});
 writeFileSync(arg('--child-pid'),String(child.pid));
}
const input=readline.createInterface({input:process.stdin});
input.on('close',()=>process.exit(0));
input.on('line',line=>{
 const request=JSON.parse(line);
 const respond=data=>send({id:request.id,type:'response',command:request.type,success:true,data});
 if(mode==='record-limits') {
  respond({recordBytes:Buffer.byteLength(line,'utf8')+1,textBytes:Buffer.byteLength(request.message??request.text??'','utf8')});
  return;
 }
 switch(request.type){
 case 'get_state': respond({model:{provider:'fixture',id:modelId},thinkingLevel,isStreaming:streaming});break;
 case 'get_messages': respond({messages:mode==='long-history' ? Array.from({length:10000},(_,index)=>({role:index%2===0 ? 'user' : 'assistant',content:[{type:'text',text:`Synthetic history ${index}: Giữ vị trí đọc.\n${'Variable height fixture only.\n'.repeat(index%7+1)}`}]})) : mode==='tools' ? toolHistory : []});break;
 case 'get_available_models': respond({models:mode==='models' ? [
  {provider:'fixture',id:'offline',name:'Fixture basic',reasoning:false},
  {provider:'fixture',id:'reasoning/variant',name:'Fixture reasoner',reasoning:true},
  {provider:'fixture',id:'rejected',name:'Fixture rejected choice',reasoning:false},
 ] : mode==='usage' ? [
  {provider:'fixture',id:'offline',name:'Known context (fixture)',reasoning:false},
  {provider:'fixture',id:'compacted',name:'Unknown context (fixture)',reasoning:false},
  {provider:'fixture',id:'missing',name:'Missing context (fixture)',reasoning:false},
 ] : [{provider:'fixture',id:'offline',reasoning:false}]});break;
 case 'get_available_thinking_levels': respond({levels:mode==='models' && modelId==='reasoning/variant' ? ['off','medium','high'] : ['off']});break;
 case 'get_session_stats':
  if(mode==='usage') {
   const usage={tokens:{input:100000,output:40000,cacheRead:650000,cacheWrite:10000,total:800000}};
   if(modelId!=='missing') {
    usage.cost=0.125;
    usage.contextUsage={tokens:modelId==='compacted' ? null : 190000,contextWindow:200000,percent:modelId==='compacted' ? null : 95};
   }
   respond(usage);
  } else respond({tokens:{total:12},cost:0,contextUsage:{tokens:12,contextWindow:1000,percent:1.2}});
  break;
 case 'get_commands':
  if(mode==='commands-empty'){respond({commands:[]});break;}
  if(mode==='extension-text') {
   send({type:'extension_ui_request',method:'setStatus',statusKey:'index',statusText:'Ready to search'});
   send({type:'extension_ui_request',method:'setWidget',widgetKey:'review',widgetLines:['Review pending','Two items']});
  }
  if(mode==='commands-timeout')break;
  if(mode==='commands-malformed'){respond({commands:'invalid'});break;}
  if(mode==='commands-error'){send({id:request.id,type:'response',command:request.type,success:false,error:'Fixture command catalog unavailable'});break;}
  respond({commands:[
   {name:'skill:fixture',description:'Synthetic skill entry',source:'skill',sourceInfo:{path:'fixture-only',scope:'project',origin:'package'}},
   {name:'prompt-fixture',description:'Synthetic prompt template',source:'prompt'},
   {name:'fixture-action',description:'Synthetic extension action',source:'extension'},
   {name:'skill:fixture',description:'Duplicate ignored by GUI',source:'skill'}
  ]});break;
 case 'prompt':
  if(mode==='reject'){send({id:request.id,type:'response',command:'prompt',success:false,error:'Fixture rejected input'});break;}
  if(mode==='crash'){process.stderr.write('Fixture diagnostic tail\n');process.exit(7);break;}
  if(mode==='handled'){respond({disposition:'handled'});break;}
  if(mode==='overflow'){process.stdout.write('x'.repeat(8*1024*1024+1));break;}
  const userContent=[{type:'text',text:request.message},...(Array.isArray(request.images)?request.images:[])];
  streaming=true;send({type:'agent_start'});
  send({type:'message_start',message:{role:'user',content:userContent}});
  send({type:'message_end',message:{role:'user',content:userContent}});
  if(mode==='hold'||mode==='clear-reject'||mode==='handled-run'){respond({disposition:mode==='handled-run'?'handled':'started'});break;}
  if(mode==='dialogs') {
   send({type:'extension_ui_request',method:'confirm',id:'same-dialog-id',title:'Synthetic owner request',message:request.message});
   send({type:'extension_ui_request',method:'input',id:'second-dialog-id',title:'Synthetic queued request',prefill:'fixture prefill'});
   respond({disposition:'started'});break;
  }
  if(mode==='images') {
   const first=Array.isArray(request.images)?request.images[0]:undefined;
   const text=`Fixture received ${Array.isArray(request.images)?request.images.length:0} image(s); mime=${first?.mimeType??'none'}; data=${first?.data??'none'}`;
   send({type:'message_start',message:{role:'assistant',content:[]}});
   send({type:'message_end',message:{role:'assistant',content:[{type:'text',text}]}});
   send({type:'agent_end'});streaming=false;send({type:'agent_settled',aborted:false});
   respond({disposition:'started'});break;
  }
  if(mode==='tools') {
   const prefix=`live-${++toolRounds}`;
   const calls=[
    {type:'toolCall',id:`${prefix}-read`,name:'read',arguments:{path:'D:/tài liệu/Unicode 😀.txt'}},
    {type:'toolCall',id:`${prefix}-bash`,name:'bash',arguments:{command:"printf 'dòng một'\nprintf 'dòng hai'"}},
    {type:'toolCall',id:`${prefix}-missing`,name:'read',arguments:{path:'unfinished.txt'}},
   ];
   for(const call of calls)send({type:'tool_execution_start',toolCallId:call.id,toolName:call.name,args:call.arguments});
   send({type:'tool_execution_update',toolCallId:calls[0].id,toolName:'read',partialResult:{content:[{type:'text',text:'partial result that must be replaced'}]}});
   const results=[
    {role:'toolResult',toolCallId:calls[1].id,toolName:'bash',isError:true,content:[{type:'text',text:'Synthetic failure 😀\n'}]},
    {role:'toolResult',toolCallId:calls[0].id,toolName:'read',isError:false,durationMs:42,content:[{type:'text',text:'Final result 😀\r\n  exact\n'}]},
   ];
   for(const result of results)send({type:'tool_execution_end',toolCallId:result.toolCallId,toolName:result.toolName,isError:result.isError,durationMs:result.durationMs,result:{content:result.content}});
   const message={role:'assistant',content:[{type:'text',text:'Synthetic tool round complete.'},...calls]};
   send({type:'message_start',message:{role:'assistant',content:[]}});
   send({type:'message_end',message});
   toolHistory.push(message,...results);
   send({type:'agent_end'});streaming=false;send({type:'agent_settled',aborted:false});
   respond({disposition:'started'});break;
  }
  if(mode==='long-history') {
   for(let index=0;index<64;index++) {
    send({type:'tool_execution_start',toolCallId:`burst-tool-${index}`,toolName:'read',args:{path:'synthetic-only.txt'}});
    send({type:'tool_execution_end',toolCallId:`burst-tool-${index}`,toolName:'read',isError:false,durationMs:index,result:{content:[{type:'text',text:'Synthetic large output; không gọi tool thật.\n'.repeat(200)}]}});
   }
   send({type:'message_start',message:{role:'assistant',content:[]}});
   let text='';
   for(let index=0;index<512;index++) {
    const delta=`Delta ${index}: tiếng Việt.\n`;text+=delta;
    send({type:'message_update',assistantMessageEvent:{type:'text_delta',contentIndex:0,delta}});
   }
   text+='AUTHORITATIVE BURST END';
   send({type:'message_end',message:{role:'assistant',content:[{type:'text',text}]}});
   send({type:'agent_end'});streaming=false;send({type:'agent_settled',aborted:false});
   respond({disposition:'started'});break;
  }
  send({type:'tool_execution_start',toolCallId:'call-1',toolName:'read',args:{path:'Cargo.toml'}});
  send({type:'tool_execution_end',toolCallId:'call-1',toolName:'read',isError:false,durationMs:2,result:{content:[{type:'text',text:'fixture only'}]}});
  send({type:'message_start',message:{role:'assistant',content:[]}});
  send({type:'message_update',assistantMessageEvent:{type:'text_delta',contentIndex:0,delta:'Xin chào 😀'}});
  send({type:'message_end',message:{role:'assistant',content:[{type:'text',text:'Xin chào 😀 thật.'}]}});
  send({type:'agent_end'});streaming=false;send({type:'agent_settled',aborted:false});
  // Deliberately acknowledge after the final event to catch fast-completion races.
  respond({disposition:'started'});break;
 case 'steer': steering.push(request.message);respond({});send({type:'queue_update',steering,followUp});break;
 case 'follow_up': followUp.push(request.message);respond({});send({type:'queue_update',steering,followUp});break;
 case 'clear_queue': {
  if(mode==='clear-reject'){send({id:request.id,type:'response',command:'clear_queue',success:false,error:'Fixture refused queue clear'});break;}
  const data={steering,followUp};steering=[];followUp=[];respond(data);send({type:'queue_update',steering,followUp});break;
 }
 case 'abort':
  if(steering.length||followUp.length){send({id:request.id,type:'response',command:'abort',success:false,error:'Queue must be cleared before abort'});break;}
  streaming=false;respond({});send({type:'agent_end'});send({type:'agent_settled',aborted:true});break;
 case 'set_model':
  if(mode==='models') {
   if(request.modelId==='rejected') {send({id:request.id,type:'response',command:request.type,success:false,error:'Fixture rejected model change'});break;}
   modelId=request.modelId;thinkingLevel='off';
  }
  if(mode==='usage') {modelId=request.modelId;thinkingLevel='off';}
  respond({provider:request.provider,id:request.modelId});break;
 case 'set_thinking_level': if(mode==='models')thinkingLevel=request.level;respond({});break;
 case 'extension_ui_response':
  if(mode==='dialogs') send({type:'extension_ui_request',method:'notify',message:`Fixture dialog reply: ${request.id}=${JSON.stringify(request.confirmed??request.value??request.cancelled)}`});
  break;
 default:send({id:request.id,type:'response',command:request.type,success:false,error:'Unknown fixture command'});
 }
});
