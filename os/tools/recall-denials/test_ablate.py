import copy
import unittest

from ablate import GROUPS, available, without


class Removals(unittest.TestCase):
    def test_each_starts_from_the_same_request(self):
        header, unseen, face = [" ".join(s for _, s in g) for g in GROUPS[:3]]
        evidence = "\n- on Friday:\n  - they said: I heard " + unseen + " (you answered then: Hi.)"
        text = header + evidence + "\n\n" + face + "\n\n"
        request = {
            "messages": [{"role": "system", "content": text}, {"role": "user", "content": face}],
            "tools": [{"description": header}],
            "temperature": 0.3,
        }
        original = copy.deepcopy(request)
        self.assertEqual(available(request), ("room", "everyone", "name", "face", "nobody", "days"))
        for key in available(request):
            result = without(request, key)
            expected = copy.deepcopy(original)
            sentence = dict(item for group in GROUPS for item in group)[key]
            expected["messages"][0]["content"] = text.replace(sentence, "", 1)
            self.assertEqual(result, expected)
            self.assertIn(evidence, result["messages"][0]["content"])
        self.assertEqual(original, request)
        with self.assertRaises(ValueError):
            without(request, "unseen")

    def test_each_paragraph_is_removed_one_sentence_at_a_time(self):
        for group in GROUPS:
            before = "\n\n"
            if group[0][0] == "guess":
                before += "What you see is what the moment below says. "
            text = before + " ".join(s for _, s in group) + "\n\n"
            body = {"messages": [{"role": "system", "content": text}]}
            self.assertEqual(available(body), tuple(key for key, _ in group))
            for key, sentence in group:
                result = without(body, key)
                self.assertEqual(result["messages"][0]["content"], text.replace(sentence, ""))

    def test_duplicates_and_unknown_forms_fail_closed(self):
        for text in ["", "You saw who said this line.\n\nYou saw who said this line."]:
            with self.assertRaises(ValueError):
                without({"messages": [{"role": "system", "content": text}]}, "gone")


if __name__ == "__main__":
    unittest.main()
