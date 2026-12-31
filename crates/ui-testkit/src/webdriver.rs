use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::Value;

use crate::Result;

pub struct Driver {
    process: Child,
    port: u16,
}

pub fn response_value(response: &[u8]) -> Result<Value> {
    let text = std::str::from_utf8(response)?;
    let (head, body) = text.split_once("\r\n\r\n").ok_or("incomplete response")?;
    let mut value: Value = serde_json::from_str(body)?;
    let value = value["value"].take();
    if head.split_whitespace().nth(1) != Some("200") {
        return Err(format!("webdriver: {}", value["message"]).into());
    }
    Ok(value)
}

impl Driver {
    pub fn start(geckodriver: &str, port: u16) -> Result<Driver> {
        let process = Command::new(geckodriver)
            .args(["--port", &port.to_string(), "--log", "fatal"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let driver = Driver { process, port };
        for _ in 0..100 {
            if driver.call("GET", "/status", None).is_ok() {
                return Ok(driver);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("geckodriver did not start".into())
    }

    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let body = body.map(Value::to_string).unwrap_or_default();
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))?;
        stream.set_read_timeout(Some(Duration::from_secs(90)))?;
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.port,
            body.len()
        )?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response)?;
        response_value(&response)
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_and_errors() {
        let ok = b"HTTP/1.1 200 OK\r\n\r\n{\"value\": 5}";
        assert_eq!(response_value(ok).unwrap(), 5);
        let bad = b"HTTP/1.1 404 Not Found\r\n\r\n{\"value\": {\"message\": \"no\"}}";
        assert!(response_value(bad).is_err());
        assert!(response_value(b"HTTP/1.1 200 OK").is_err());
    }
}
