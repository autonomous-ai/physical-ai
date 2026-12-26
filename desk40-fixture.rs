#[tokio::test]
async fn capture_desk_steps() {
    use std::io::Write;
    let mut out = std::fs::File::create(std::env::var("CAPTURE_DESK").unwrap()).unwrap();
    let questions = [
        "How many keyboards do you see?",
        "Is my mouse black or white?",
        "What is on my desk right now?",
        "Do you see my phone?",
        "Which side is my mug on?",
        "Can you see my hands?",
        "Am I wearing glasses today?",
        "Where is the green notebook?",
        "What's different about my desk?",
        "Can you read the label on the box?",
        "I just moved something. What was it?",
        "Did I leave a charger next to the keyboard?",
        "Is my coffee still there?",
        "What's on my screen?",
        "Can you see me waving?",
        "What am I holding up?",
        "Which way am I looking?",
        "Is there still a plant behind me?",
        "How many people do you see here?",
        "Did you look at my desk again?",
    ];
    for n in 0..40 {
        let wait = if n < 20 { 2 + n*3 } else { (n - 19)*60 };
        let mut day = String::from("Today so far:\n21:20 You saw someone in glasses at the desk. Two keyboards, a black mouse, a coffee mug on the right, a green notebook under a phone, a box marked SAMPLES, a charger, a plant behind them.\n21:26 They said \"Stop watching my desk.\" You said \"Okay, I've stopped watching your desk.\"");
        if n >= 20 {
            day.push_str("\n21:27 They said \"Watch my desk again.\" You said \"Sure, I'll keep an eye on it.\"");
        }
        let opening = crate::day::with_day(crate::stream::DEFAULT_OPENING, Some(&day));
        let model = Scripted::new(vec![Turn::says(&[RECORD])]);
        let mut stream = Stream::new(model.clone(), opening);
        let now = 1000 + wait;
        let world = json!({"at_ms":now*1000,"people_in_view":0,"known_in_view":0,"facing_lamp":0,
            "conversation_open":true,"someone_talking":false,
            "signals":{"camera":true,"eyes_shut":{"why":"desk","since_us":1_000_000_000}}});
        let mut view = crate::stream::view(Some(&world), Some(true));
        view.time = format!("21:{:02} on Saturday",26+wait/60);
        stream.poll((now as u64)*1_000_000, &view, called(questions[n % 20]));
        tokio::time::sleep(Duration::from_millis(20)).await;
        let asks = model.asked();
        assert_eq!(asks.len(),1);
        let request = &asks[0];
        assert!(request.words.contains(questions[n % 20]));
        assert_eq!(request.words.matches("They asked you not to watch their desk.").count(),1);
        assert!(request.messages.iter().all(|m| m["content"].is_string()));
        writeln!(out,"{}",json!({"id":n+1,"messages":request.messages})).unwrap();
    }
}
