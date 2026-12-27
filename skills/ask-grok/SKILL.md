---
name: ask-grok
description: Ask Grok when the person wants Grok to answer or wants to hear what people have posted on X. This sends their spoken question to a separate chatbot on their paid xAI account. General news is available through web search. Questions about Grok itself are yours to answer.
when: When asked for an answer from Grok or for posts on X. The person pays xAI for each request.
---

# Ask Grok

Ask “Hey Lamp, ask Grok about the launch” or “What are people on X
saying about the launch?” The lamp asks Grok to search the web and X,
then gives a short answer with the sources named aloud. A general news
question can use the lamp's ordinary search. For a follow-up, name the subject again.
Grok receives your current question, including words on either side of
a pause. Earlier answers stay out of the request.

It uses your own xAI API key, linked in the Autonomous app as Ask Grok:
you pay xAI, and the key stays on the lamp and goes only to xAI
(`docs/services.md`, "Ask Grok"). Without it the lamp says "Ask Grok isn't
linked yet; add your xAI key in the app." A key xAI refuses is said in one
line. Long research ("compare three keyboards and write a doc") is still
handed to your agent as a task.

It never speaks on its own and is never offered unprompted. It keeps
nothing of what it read; the journal says only that a read was made and
how it ended.

Not yet: a daily briefing ("every morning at 8, tell me the AI news"):
the lamp's timed and proactive skills say fixed words, and a question to
Grok needs the model.

An installable skill: from the Skills Store, not in the product.

## Store listing

- **Name:** Ask Grok
- **One line:** Ask for Grok’s answer or hear what people are saying on X.
- **Description:** Ask for Grok’s answer or for posts on X. The lamp passes
  your spoken question to Grok and tells you what its sources say.
  You pay xAI directly through your own account.
- **Needs:** Ask Grok linked in the app with your own xAI API key (get one
  at https://console.x.ai).
