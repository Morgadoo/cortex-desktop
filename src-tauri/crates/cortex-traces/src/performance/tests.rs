use super::*;

fn sample(db: &Connection) -> Value {
    report(db, 100, |_| Value::Null).unwrap()
}

#[test]
fn measured_requests_only() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        performance(d.path(), 0, |_| unreachable!()).unwrap()["requests"],
        json!([])
    );
    assert!(!chat_dir(d.path()).exists());
    with(d.path(), |db| {
        db.execute_batch("INSERT INTO runs(id,conversation,started_at,model,outcome,millis,model_ms,tool_ms,wait_ms,retry_ms,parent) VALUES
          ('before','x',99,'m','done',500,100,100,100,100,NULL),
          ('old','x',100,'m','done',NULL,NULL,NULL,NULL,NULL,NULL),
          ('a','x',200,'m','done',1000,300,200,350,50,NULL),
          ('worker','x',201,'m','done',800,700,0,0,0,'a'),
          ('overlap','x',300,'m','done',500,300,300,250,100,NULL),
          ('missing','x',400,'m','done',1000,300,100,NULL,0,NULL),
          ('outside','x',500,'acp/x','done',5000,NULL,NULL,NULL,NULL,NULL);
          INSERT INTO model_calls(run,step,model,at,millis,input_tokens,output_tokens,cost,outcome,estimate,counted,first_ms,error) VALUES
          ('old',0,'old',101,20,1,1,0,NULL,NULL,NULL,NULL,NULL),
          ('a',0,'m',240,40,4,6,0.25,'ok',0,1,20,NULL),
          ('worker',0,'m',250,30,1,2,0.5,'ok',0,1,10,NULL),
          ('a',1,'m',280,30,3,7,0,'ok',0.2,1,30,NULL),
          ('a',1,'m',290,10,0,0,0,'failed',0,NULL,NULL,'timeout'),
          ('a',1,'m',300,10,0,0,0,'failed',0,NULL,NULL,'secret'),
          ('missing',1,'free',440,10,2,2,0,'ok',0,1,NULL,NULL);
          INSERT INTO tool_calls(run,tool,at,millis,ok,run_ms,wait_ms,outcome) VALUES
          ('a','read',250,100,1,20,80,'ok'),('a','read',260,60,0,60,0,'failed'),
          ('a','read',265,15,1,15,0,'ok'),('a','read',270,900,1,NULL,900,'not_run'),
          ('missing','/secret',450,200,1,NULL,NULL,NULL);")?;
        let s = sample(db);
        assert_eq!(s["total"],1500);
        assert_eq!(s["parts"],json!([450,200,600,150,100]));
        assert_eq!(s["measured"],2);
        assert_eq!(s["legacy"],true);
        assert_eq!(s["since"],200);
        assert_eq!(s["unknown"],3);
        assert_eq!(s["cost"],0.75);
        assert_eq!(s["tools"],json!([["read",3,20,60,1,3],["",1,null,null,0,0]]));
        assert_eq!(s["models"][0]["cost"],0.0);
        assert_eq!(s["models"][1],json!({"name":"m","tokens":23,"counted":3,"replies":3,"first":20,"timed":3,"cost":0.75,"unknown":1}));
        assert!(s["models"][2]["cost"].is_null());
        assert!(s["models"][2]["first"].is_null());
        assert_eq!(s["failures"],json!([[false,"read","failed",1],[true,"m","failed",1],[true,"m","timeout",1]]));
        assert!(!s.to_string().contains("secret"));
        assert_eq!(s["requests"].as_array().unwrap().len(),5);
        assert_eq!(s["requests"][3]["steps"][1],json!({"at":250,"model":false,"name":"read","ms":20,"first":null,"wait":80,"failure":"","status":null}));
        db.execute_batch("UPDATE runs SET model_ms=NULL")?;
        assert_eq!(sample(db)["measured"],0);
        assert_eq!(sample(db)["total"],0);
        Ok(())
    }).unwrap();
}

#[test]
#[ignore = "times a month of invented requests"]
fn thirty_days() {
    let d = tempfile::tempdir().unwrap();
    with(d.path(),|db| db.execute_batch("BEGIN;
      WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<1800)
      INSERT INTO runs(id,conversation,model,started_at,millis,model_ms,tool_ms,wait_ms,retry_ms,outcome)
      SELECT i,'c','m',i*1440000,5000,3000,1000,500,0,'done' FROM seq;
      WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<8)
      INSERT INTO model_calls(run,step,model,at,millis,input_tokens,output_tokens,cost,outcome,counted) SELECT id,i,model,started_at+i,375,20,30,0.01,'ok',1 FROM runs,seq;
      WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<15)
      INSERT INTO tool_calls(run,tool,at,millis,ok,run_ms,outcome) SELECT id,'read',started_at+i,50,1,50,'ok' FROM runs,seq; COMMIT;")).unwrap();
    let start = std::time::Instant::now();
    let s = performance(d.path(), 0, |_| json!("Example")).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(s["measured"], 1800);
    assert_eq!(s["tools"][0][1], 27000);
    assert_eq!(s["models"][0]["replies"], 14400);
    eprintln!(
        "report {elapsed:?}; {} bytes including steps; with serialization {:?}",
        s.to_string().len(),
        start.elapsed()
    );
}
