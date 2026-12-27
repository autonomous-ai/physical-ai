// Compile as a pai-services example. Read a single synthetic fixture on stdin.
// No real credentials, transport, sockets, or account writes are used.
use pai_services::{
    mail::{Failure, Mail, MailAsk, MailItem, Outgoing, Pick},
    net::{Call, Http, NotDone, Reply},
    serve::Services,
    store::Store,
};
use serde_json::{Value, json};
struct Events(Value);
impl Http for Events {
    async fn send(&self, call: Call) -> Result<Reply, NotDone> {
        assert!(
            call.url
                .starts_with("https://www.googleapis.com/calendar/v3/calendars/primary/events?")
        );
        Ok(Reply {
            status: 200,
            body: json!({"items":self.0}).to_string().into_bytes(),
            ..Default::default()
        })
    }
}
struct Inbox(Vec<MailItem>);
impl Mail for Inbox {
    async fn login(&self, _: &str, _: &str) -> Result<(), Failure> {
        Ok(())
    }
    async fn read(&self, _: &str, _: &str, ask: &MailAsk) -> Result<Vec<MailItem>, Failure> {
        Ok(match ask {
            MailAsk::Recent(n) => self.0.iter().take(*n).cloned().collect(),
            MailAsk::Message(id) => self.0.iter().filter(|m| m.id == *id).cloned().collect(),
            _ => panic!("unexpected mail read"),
        })
    }
    async fn attachment(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &Pick,
    ) -> Result<Option<MailItem>, Failure> {
        panic!()
    }
    async fn send(&self, _: &str, _: &str, _: &Outgoing) -> Result<(), Failure> {
        panic!()
    }
    async fn draft(&self, _: &str, _: &str, _: &Outgoing) -> Result<Option<u32>, Failure> {
        panic!()
    }
    async fn edit_draft(
        &self,
        _: &str,
        _: &str,
        _: u32,
        _: Option<&Outgoing>,
    ) -> Result<Option<u32>, Failure> {
        panic!()
    }
}
fn main() {
    let input: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let args = &input["call"]["args"];
    let code = args["service"].as_str().unwrap();
    let rows = input["rows"].as_array().unwrap();
    let mut inbox = vec![];
    let mut items = json!([]);
    let credential = match code {
        "gmail" => {
            for (i, m) in rows.iter().enumerate() {
                inbox.push(MailItem {
                    id: (i + 1).to_string(),
                    from: m["from"].as_str().unwrap().into(),
                    subject: m["subject"].as_str().unwrap().into(),
                    text: m["snippet"].as_str().unwrap().into(),
                    date: "Sun, 27 Dec 2026 07:00:00 +0700".into(),
                    ..Default::default()
                });
            }
            json!({"auth_type":"pat","api_key":"inventedexamplex","credentials":{"email":"ana@example.test"}})
        }
        "google_calendar" => {
            items = json!(rows);
            json!({"auth_type":"oauth","access_token":"fixture","expires_in":3600,"scopes":["https://www.googleapis.com/auth/calendar.events"]})
        }
        _ => panic!("unexpected account"),
    };
    let dir = tempfile::tempdir().unwrap();
    let services = Services::new(
        Store(dir.path().join("s")),
        Events(items),
        Inbox(inbox),
        None,
    )
    .with_skill_reads(true);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let line = json!({"op":"set","code":code,"connector":credential});
            let (reply, _) = services.admin(&line.to_string()).await;
            assert_eq!(reply["ok"], true, "{reply}");
            let request = input["call"].to_string();
            assert_eq!(input["call"]["name"], "service_read");
            let result = if input["owner"] == true {
                services.tool(&request).await
            } else {
                services.skill_tool(&request).await
            };
            println!("{result}");
        });
}
