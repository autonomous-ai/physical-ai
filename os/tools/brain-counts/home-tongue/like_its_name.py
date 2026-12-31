#!/usr/bin/env python3
"""Does everyday Vietnamese sound like the lamp's name? "Hay lắm" is "very good", "hai làm" "Hai is doing", and by its sound a call was sure in 15 of 15 (Pipeline, #13392, 8258481928).

    python3 -B -I like_its_name.py make FOLDER                                   sound files by the Mac's one Vietnamese voice, each at three speeds; nothing sounds aloud
    python3 -B -I like_its_name.py read FOLDER PAI_NAME MODELS [OPTION ...]      `pai-name check` over them, as the lamp runs it (--step-ms 10); a folder with the three models
    python3 -B -I like_its_name.py --test

The sentences were picked for sounding like it, so the share among them is no share of everyday talk: it says that such words are taken for the name, not how often they come.
One made voice, clean, no room."""
import os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

SPEEDS = (150, 185, 220)
NOBODY_CALLS = (
    "Món này ngon, hay lắm.",
    "Phim đó hay lắm, bạn xem chưa?",
    "Hay lắm! Con làm tốt lắm.",
    "Bài hát này hay lắm, mở lại đi.",
    "Hai làm việc ở đâu?",
    "Anh Hai làm xong chưa?",
    "Anh Hai làm gì mà lâu thế?",
    "Chị Hai làm bánh ngon lắm.",
    "Ý tưởng đó hay lắm, mình làm luôn đi.",
    "Hay là mình đi ăn phở?",
    "Hay làm lại từ đầu?",
    "Trời hôm nay đẹp lắm.",
    "Em mệt lắm rồi.",
    "Cuốn sách này hay lắm, đọc đi.",
    "Hai lần rồi mà chưa được.",
    "Cô ấy hát hay lắm.",
    "Hay lắm, vậy chiều nay gặp nhé.",
    "Làm ơn đưa giúp mình cái kéo.",
    "Hôm nay làm về muộn.",
    "Anh ấy nói chuyện hay lắm.",
    "Này, làm xong bài tập chưa?",
    "Ê, làm gì đó?",
    "Ở đây lạnh lắm.",
    "Lắm lúc cũng thấy buồn.",
    "Hay lắm, đúng rồi đó.",
    "Hai lăm nghìn một ký.",
    "Nhà mình có hai lăm người.",
    "Hai năm rồi chưa về quê.",
    "Kế hoạch này hay lắm nhưng tốn tiền.",
    "Ngày mai mấy giờ họp?",
)
CALLS = (
    "Hey Lamp, mấy giờ rồi?",
    "Hey Lamp, hôm nay trời thế nào?",
    "Hey Lamp, bật đèn lên.",
    "Hey Lamp, kể chuyện đi.",
    "Hey Lamp, đi ngủ đi.",
    "Hey Lamp, hai cộng hai bằng mấy?",
    "Hey Lamp, nhắc mình uống nước nhé.",
    "Hey Lamp, dừng lại.",
)


def make(folder):
    os.makedirs(folder, exist_ok=True)
    for kind, some in (("nobody", NOBODY_CALLS), ("call", CALLS)):
        for number, text in enumerate(some):
            for speed in SPEEDS:
                subprocess.run(["say", "-v", "Linh", "-r", str(speed), "-o", os.path.join(folder, f"{kind}-{number:02d}-{speed}.wav"), "--data-format=LEI16@16000", f"[[slnc 700]] {text} [[slnc 700]]"], check=True)


def highest(text):
    """FILE -> its highest score, of what `pai-name check` prints."""
    rows = (row.split("\t") for row in text.splitlines())
    return {os.path.basename(row[0])[:-4]: float(row[3]) for row in rows if len(row) == 4 and row[1] == "highest"}


def report(best, out=print):
    out("| | files | 0.9 and more | 0.8 | 0.6 | 0.5 |\n|---|---:|---:|---:|---:|---:|")
    for kind, name in (("call", "calls"), ("nobody", "nobody calls")):
        its = [score for file, score in best.items() if file.startswith(kind)]
        out(f"| {name} | {len(its)} | " + " | ".join(str(sum(score >= least for score in its)) for least in (.9, .8, .6, .5)) + " |")
    sure = {file.split("-")[1] for file, score in best.items() if file.startswith("nobody") and score >= .9}
    out(f"sentences with nobody calling that were sure at one speed at least: {len(sure)} of {len(NOBODY_CALLS)}")


def read(folder, program, models, options):
    files = sorted(os.path.join(folder, name) for name in os.listdir(folder) if name.endswith(".wav"))
    run = lambda some: subprocess.run([program, "check", models, *(options or ["--step-ms", "10"]), *some], capture_output=True, text=True, check=True).stdout
    with ThreadPoolExecutor(6) as pool:
        best = highest("".join(pool.map(run, [files[at:at + 6] for at in range(0, len(files), 6)])))
    if len(best) != len(files):
        sys.exit(f"{len(files) - len(best)} of {len(files)} files without a score: NOT COUNTED")
    report(best)


def test():
    best = highest("/a/nobody-00-150.wav\theard\t1.28\t0.95\n/a/nobody-00-150.wav\thighest\t1.36\t0.95\n/a/nobody-01-150.wav\thighest\t1\t0.55\n/a/call-00-150.wav\thighest\t1\t0.99\n")
    told = []
    report(best, told.append)
    assert told[1:] == ["| calls | 1 | 1 | 1 | 1 | 1 |", "| nobody calls | 2 | 1 | 1 | 1 | 2 |", f"sentences with nobody calling that were sure at one speed at least: 1 of {len(NOBODY_CALLS)}"], told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 3 and sys.argv[1] == "make":
        make(sys.argv[2])
    elif len(sys.argv) >= 5 and sys.argv[1] == "read":
        read(*sys.argv[2:5], sys.argv[5:])
    else:
        sys.exit(__doc__)
