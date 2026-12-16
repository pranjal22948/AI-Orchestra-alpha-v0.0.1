use super::*;
use std::io::{Read,Write};
use std::net::TcpListener;
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};

pub fn hardware()->Value {
 let mut v=mem().unwrap_or_else(|e|json!({"error":e.to_string()}));
 v["os"]=json!(std::env::consts::OS);
 v["threads"]=json!(std::thread::available_parallelism().map(|n|n.get()).ok());
 v["wsl"]=json!(fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().to_lowercase().contains("microsoft"));

 v["gpu_detected"]=json!(v["vram_free"].is_number()); v
}
// Bounded, model-free CPU and memory workload proxies, not hardware certification.
pub fn bench()->Value {
 let m=match mem(){Ok(v)=>v,Err(e)=>return json!({"error":e.to_string()})};
 if m["available"].as_u64().unwrap_or(0)<4096 || m["psi_full"].as_f64().unwrap_or(0.)>5. {return json!({"error":"memory reserve breached"})}
 let start=Instant::now(); let mut count=0u64; let mut digest=[0u8;32];
 while start.elapsed()<Duration::from_secs(1){for _ in 0..256 {digest=Sha256::digest(digest).into();count+=1;} }
 let rate=count as f64/start.elapsed().as_secs_f64();
 let a=vec![7u8;8*1024*1024];let mut b=vec![0u8;a.len()];let t=Instant::now();let mut bytes=0u64;
 while t.elapsed()<Duration::from_secs(1){b.copy_from_slice(std::hint::black_box(&a));std::hint::black_box(&b);bytes+=a.len() as u64;}
 json!({"sha256_operations_per_second":rate,"memory_copy_mib_s":bytes as f64/1048576./t.elapsed().as_secs_f64(),"hardware":hardware(),"scope":"short CPU and cached memory proxy; no GPU stress"})
}
// Read-only loopback dashboard; telemetry sampled independently of requests.
pub fn serve(port:u16)->Result<()> {
 let listener=TcpListener::bind(("127.0.0.1",port))?;
 let cache=Arc::new(std::sync::Mutex::new(hardware()));let c=cache.clone();
 std::thread::spawn(move||loop{std::thread::sleep(Duration::from_secs(3));let v=hardware();if let Ok(mut x)=c.lock(){*x=v;}});
 for s in listener.incoming(){let mut s=s?;s.set_read_timeout(Some(Duration::from_secs(2)))?;s.set_write_timeout(Some(Duration::from_secs(2)))?;let mut buf=[0u8;4096];let Ok(n)=s.read(&mut buf) else{continue};let request=String::from_utf8_lossy(&buf[..n]);let path=request.lines().next().unwrap_or("");let allowed=request.lines().find_map(|l|{let (k,v)=l.split_once(':')?;if k.eq_ignore_ascii_case("host"){Some(v.trim())}else{None}}).is_some_and(|v|v==format!("127.0.0.1:{port}")||v==format!("localhost:{port}"));let (status,kind,body)=if !allowed{("403 Forbidden","text/plain","Forbidden".into())}else if path.starts_with("GET /api/telemetry "){("200 OK","application/json",cache.lock().map_err(|_|err("cache poisoned"))?.to_string())}else if path.starts_with("GET / "){("200 OK","text/html",include_str!("dashboard.html").to_string())}else{("404 Not Found","text/plain","Not found".into())};let _=write!(s,"HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'\r\n\r\n{body}",body.len());}Ok(())
}
// Explicit CPU mode permits absent GPU telemetry; GPU mode fails closed.
pub fn supervise(reserve:u64,cpu:bool,program:&str,args:&[String])->Result<()> {
 let check=||->Result<()> {let m=mem()?;if num(&m,"available")?<reserve||m["psi_full"].as_f64().unwrap_or(0.)>5. {return Err(err("memory pressure"))}if !cpu && !m["temperature"].as_u64().is_some_and(|t|t<82){return Err(err("GPU temperature unavailable or unsafe"))}Ok(())};
 check()?;let mut child=Command::new(program).args(args).spawn()?;let stop=Arc::new(AtomicBool::new(false));let flag=stop.clone();ctrlc::set_handler(move||{flag.store(true,Ordering::SeqCst);}) .map_err(|e|{let _=child.kill();let _=child.wait();e})?;
 loop{if let Some(s)=child.try_wait()?{return if s.success(){Ok(())}else{Err(err("engine exited unsuccessfully"))}}let result=check();if stop.load(Ordering::SeqCst)||result.is_err(){let _=child.kill();let _=child.wait();return result}std::thread::sleep(Duration::from_secs(2));}
}
