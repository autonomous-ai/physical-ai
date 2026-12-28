
    /// Said to the voice, and ended there before anybody heard it, as somebody spoke: told again, it is one look and not two.
    #[tokio::test]
    async fn kw_a_promise_nobody_heard_yet_is_one_look() {
        const PROMISE: &str = "Two pages, two answers. Let me try again.";
        let back = || Turn::says(&[]).calling(search::NAME, json!({"query": "Hue radar"}));
        let (room, web, mind, _) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&[PROMISE]),
            back().undone(),
            back().undone(),
        ]);
        asked(&mind).await;
        let yes = || Turn::says(&["yes"]).undone();
        mind.thinks_first_with(Scripted::new(vec![yes(), yes()]));
        web.send(Ok(rain())).unwrap();
        assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
        until(|| room.queries.lock().unwrap().len() == 2).await;
        ends(&room, "dropped", Some("user_interrupted"), Some(0));
        let second = asked_again(&room, &mind).await;
        assert!(worded(&mind, &second).await.said);
        tokio::time::sleep(Duration::from_millis(400)).await;
        let queries = room.queries.lock().unwrap().clone();
        println!("KW searched {queries:?}, said {:?}", room.said.lock().unwrap());
        assert_eq!(queries.len(), 2, "one promise, one look");
    }

    /// What they heard goes to memory once.
    #[tokio::test]
    async fn kw_what_they_heard_goes_to_memory_once() {
        const PROMISE: &str = "Two pages, two answers. Let me try again.";
        let (room, web, mind, _) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&[PROMISE]),
            Turn::says(&[]).calling(search::NAME, json!({"query": "Hue radar"})).undone(),
            Turn::says(&["Dry by nine."]),
        ]);
        asked(&mind).await;
        mind.thinks_first_with(Scripted::new(vec![Turn::says(&["yes"]).undone()]));
        web.send(Ok(rain())).unwrap();
        voice_is_free(&mind).await;
        mind.tell_found();
        let ask = turn_asked(&room, 1).await;
        let _ = mind.looked.lock().unwrap()[0].asked.written.set((3, 9));
        assert!(worded(&mind, &ask).await.said);
        until(|| room.queries.lock().unwrap().len() == 2).await;
        ends(&room, "did", None, None);
        mind.tell_found();
        voice_is_free(&mind).await;
        web.send(Ok(rain())).unwrap();
        until(|| room.asked.lock().unwrap().iter().any(|one| one.id != ask.id)).await;
        let second = room.asked.lock().unwrap().iter().find(|one| one.id != ask.id).cloned();
        assert!(worded(&mind, &second.unwrap()).await.said);
        ends(&room, "did", None, None);
        mind.tell_found();
        let found = |one: &&Value| one["op"] == "found";
        let kept: Vec<String> = (room.journalled.lock().unwrap().iter().filter(found))
            .map(|one| one["text"].as_str().unwrap().to_owned())
            .collect();
        println!("KW to memory {kept:?}");
        assert_eq!(kept.join(" ").matches("Let me try again").count(), 1, "{kept:?}");
        assert!(kept.join(" ").contains("Dry by nine."));
    }
