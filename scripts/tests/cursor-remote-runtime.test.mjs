import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { spawn } from "node:child_process";
import { execute } from "../../tools/cursor_remote/runtime_worker.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { emailHash } from "../../tools/cursor_remote/qualification.mjs";
import { field, frame } from "../../tools/cursor_remote/protocol.mjs";
import { fields } from "../../tools/cursor_remote/protobuf_wire.mjs";

const json = (value) => ({ status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
function fixture(change = {}) {
  const token = `header.${Buffer.from(JSON.stringify({sub:"github|fixture",exp:Date.now()/1000+600})).toString("base64url")}.signature`;
  const origin = "https://agentn.global.api5.cursor.sh";
  const values = {
    [endpoints.me]: {authId:"github|fixture",email:"owner@example.test"},
    [endpoints.usage]: {membershipType:"free",limitType:"user",individualUsage:{
      onDemand:{enabled:false,used:change.paid?1:0},plan:{totalPercentUsed:0.5}}},
    [endpoints.grants]:{},[endpoints.teams]:{},[endpoints.stripe]:{membershipType:"free",customerBalance:0},
    [endpoints.hardLimit]:{noUsageBasedAllowed:true},
    [endpoints.models]:{models:[{modelId:"default"}]},[endpoints.defaultModel]:{model:{modelId:"default"}},
    [endpoints.cliModels]:{models:[{modelId:"default"}]},[endpoints.cliDefaultModel]:{model:{modelId:"default"}},
    [endpoints.serverConfig]: {http2Config:"UNSPECIFIED",
      agentUrlConfig:{agentUrl:origin,agentnUrl:change.route?"https://other.invalid":origin,localLoopInferenceUrl:origin}},
  };
  const calls = [], bodies = [], controller = new AbortController();
  let authorized = 0, sent = 0;
  return {
    calls, bodies, counts:()=>({authorized,sent}),
    run:()=>execute({token,emailHash:emailHash("owner@example.test"),prompt:"x".repeat(2048),proxyPort:1,
      images:change.images}, {
      signal:controller.signal,
      authorize:async()=>{authorized++;if(change.revoke)throw new ProbeError("authorization_changed");},
      sent:()=>{sent++;},
      call:async(url,options)=>{
        calls.push(url);
        if(url===endpoints.parameterModels) return {status:200,contentType:"application/proto",
          body:field(2,Buffer.concat([field(1,"default"),field(5,1),field(46,0),field(30,field(3,0))]))};
        if(url!==endpoints.run) {assert.ok(Object.hasOwn(values,url));return json(values[url]);}
        bodies.push(options.body);
        await options.beforeSend();
        options.onSent();
        if(change.error) throw new ProbeError("request_timeout");
        options.onChunk(Buffer.concat([frame(field(1,field(1,field(1,"REMOTE RESULT")))),
          frame(field(1,field(14,Buffer.alloc(0)))),frame(Buffer.from("{}"),2)]));
        return {status:200};
      },
    }),
  };
}
test("runtime preserves user prompt and admits one verified text Run",async()=>{
  const f=fixture();assert.equal((await f.run()).text,"REMOTE RESULT");
  assert.deepEqual(f.counts(),{authorized:1,sent:1});
  assert.equal(f.calls.filter(x=>x===endpoints.run).length,1);
});
test("production text worker passes inline images into its single Run body", async () => {
  const data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  const f = fixture({images:[{mime:"image/png",data}]});
  assert.equal((await f.run()).text, "REMOTE RESULT");
  assert.equal(f.bodies.length, 1);
  let bytes = f.bodies[0].subarray(5);
  for (const tag of [1, 2, 1, 1, 3, 1, 8]) {
    const matches = fields(bytes).filter((v) => v.tag === tag);
    assert.equal(matches.length, 1); assert.equal(matches[0].wire, 2);
    bytes = matches[0].value;
  }
  assert.deepEqual(bytes, Buffer.from(data, "base64"));
});
test("runtime refuses paid state, wrong route, revoked grant and never replays",async()=>{
  for(const change of [{paid:true},{route:true},{revoke:true},{error:true}]) {
    const f=fixture(change);await assert.rejects(f.run());
    assert.equal(f.counts().sent,change.error?1:0);
    assert.ok(f.calls.filter(x=>x===endpoints.run).length<=1);
  }
});

const bootstrap = fs.readFileSync(new URL("../../tools/cursor_remote/runtime_bootstrap.mjs",import.meta.url),"utf8");
function childFixture(source, command=true) {
  return new Promise((resolve,reject)=>{
    const child=spawn(process.execPath,["--input-type=module","--eval",bootstrap],
      {windowsHide:true,env:{SystemRoot:process.env.SystemRoot??""},stdio:["pipe","pipe","pipe"]});
    let output="",errors="";
    const timer=setTimeout(()=>{child.kill();reject(new Error("fixture timeout"));},5000);
    child.stdout.on("data",(chunk)=>{
      output+=chunk;
      if(command&&output.includes('"authorize"')) {command=false;child.stdin.write('{"command":"send"}\n');}
    });
    child.stderr.on("data",chunk=>{errors+=chunk;});
    child.once("error",reject);
    child.once("close",code=>{clearTimeout(timer);resolve({code,output,errors});});
    child.stdin.write(JSON.stringify({sources:{"runtime_worker.mjs":source},request:{token:"secret-fixture"}})+"\n");
  });
}
test("embedded bootstrap imports only supplied modules, private IPC, orderly EOF",async()=>{
  const r=await childFixture(`export async function execute(input,{authorize,sent}) {
    await authorize();sent();return {text:"answer",requestedModel:"default"};}`);
  assert.equal(r.code,0,r.errors);
  assert.deepEqual(r.output.trim().split("\n").map(JSON.parse).map(v=>v.event),["authorize","sent","completed"]);
  assert.ok(!r.output.includes("secret-fixture"));assert.equal(r.errors,"");
});
test("embedded worker failure never prints native secrets or stacks",async()=>{
  const r=await childFixture(`export async function execute(input){throw new Error(input.token);}`);
  assert.equal(r.code,0);
  assert.deepEqual(JSON.parse(r.output),{event:"failed",code:"worker_failed"});
  assert.equal(r.errors,"");
});
test("embedded completed IPC preserves optional public thinking separately", async () => {
  const r = await childFixture(`export async function execute(input,{authorize,sent}) {
    await authorize();sent();return {text:"answer",thinking:"public thinking",requestedModel:"default"};}`);
  assert.equal(r.code, 0);
  const result = r.output.trim().split("\n").map(JSON.parse).at(-1);
  assert.deepEqual(result, {event:"completed",text:"answer",thinking:"public thinking",requestedModel:"default"});
});
