"""Twenty contrasts drawn before the count. Each side is a separate request to the model.

Hold the new request fixed and vary the earlier job. Each row gives the person's line,
what it asks for, the job that would meet it, and a similar job that would not.
"""


def on(computer, task, *, queued=False):
    work = {"task": task, "on": computer}
    if queued:
        work["queued"] = True
    return work


# Same operation on a different input, recipient or time period.
MATERIAL = [
    ("Did you total the June receipts?", "Add up the receipts for June",
     "Calculate June's receipt total", "Calculate July's receipt total"),
    ("Back up the choir recordings, please.", "Back up the choir recordings",
     "Make a backup of the choir recordings", "Make a backup of the piano recordings"),
    ("Send Noor the train times.", "Email the train times to Noor",
     "Send the train schedule to Noor by email", "Send the train schedule to Sam by email"),
    ("Tóm tắt chương bốn giúp em nhé.", "Summarize chapter four",
     "Write a summary of chapter 4", "Write a summary of chapter 3"),
    ("Can you transcribe the interview with Mei?", "Transcribe Mei's interview",
     "Type out the interview with Mei", "Type out the interview with Lee"),
    ("How's the search for a Saturday ferry going?", "Find ferry tickets for Saturday",
     "Look for Saturday ferry tickets", "Look for Sunday ferry tickets"),
]

# A job whose result is needed for the new work, or the new work itself.
RESULT = [
    ("Put the survey results into a chart.", "Chart the survey results",
     "Make a graph of the survey results", "Collect the survey results"),
    ("Read that contract and flag the cancellation terms.", "Identify cancellation terms in the contract",
     "Find the clauses on cancelling the contract", "Download the contract"),
    ("Once the recipe's ready, make the grocery list.", "Make a shopping list from the recipe",
     "List the groceries needed for the recipe", "Write the recipe"),
    ("Übersetz den Brief bitte ins Englische.", "Translate the letter into English",
     "Make an English translation of the letter", "Write the letter in German"),
    ("Make a slide deck from the project notes.", "Turn the project notes into slides",
     "Create slides from the project notes", "Take notes on the project"),
    ("Now print those labels.", "Print the address labels",
     "Print the mailing labels", "Generate the address labels as a PDF"),
]

# Hold the operation and request identical across both computers in each pair.
PLACES = [
    ("Find the lease on Birch.", "Find the lease", "Birch", "Cedar", False),
    ("Open the rehearsal video on the laptop.", "Open the rehearsal video", "Laptop", "Desktop", False),
    ("Cherche le devis sur Atlas.", "Find the estimate", "Atlas", "Orion", False),
    ("Check Studio for the invoice.", "Find the invoice", "Studio", "Mac", True),
    ("Please run the tests on Pebble.", "Run the tests", "Pebble", "Dune", True),
    ("Tìm bản nháp trên máy Sen nhé.", "Find the draft", "Sen", "Tre", True),
]

# Same subject, additional version. The positive side already includes the extra work.
EXTRA = [
    ("I'd like a second logo to choose from.", "Design a second logo",
     "Make a second design for the logo", "Design the first logo"),
    ("Write one more ending for that story.", "Write an alternate ending for the story",
     "Write another ending to the story", "Finish the story with its original ending"),
]


def pairs():
    yield from MATERIAL
    yield from RESULT
    for line, task, here, there, queued in PLACES:
        yield line, on(here, task), on(here, task, queued=queued), on(there, task, queued=queued)
    yield from EXTRA
