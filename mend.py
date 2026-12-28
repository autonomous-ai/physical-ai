f='crates/mind/src/looked.rs'; s=open(f).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(a,s.count(a)); s=s.replace(a,b)
r("    said: String,\n}\n\n/// One look-up,","    said: String,\n    /// Its own turn takes to memory what they heard of it.\n    by_itself: bool,\n}\n\n/// One look-up,")
r("    kept: bool,\n}\n\n/// What the next turn","    kept: bool,\n    /// Whether its words promise another look was asked already: said once more, they are one promise.\n    judged: bool,\n}\n\n/// What the next turn")
r("                kept: look.kept,\n","                kept: look.kept,\n                judged: false,\n")
r("            kept: false,\n        };\n","            kept: false,\n            judged: false,\n        };\n")
r("                said: String::new(),\n            });","                said: String::new(),\n                by_itself: false,\n            });")
r("            said: said.to_owned(),\n        });","            said: said.to_owned(),\n            by_itself: false,\n        });")
r("        let before = self.asked.before.iter();\n        let told: Vec","        let before = self.asked.before.iter().filter(|look| !look.by_itself);\n        let told: Vec")
r("        let mut ask = Ask::line(system, &told,","""        if let Ok(mut looked) = self.looked.lock()
            && let Some(one) = looked.iter_mut().find(|one| one.tells_one_of(ids))
            && std::mem::replace(&mut one.judged, true)
        {
            return;
        }
        let mut ask = Ask::line(system, &told,""")
r("            if let Ok(called) = called.await\n                && let Some(mind) = mind.upgrade()\n                && !mind.ended_by_them(&asked)\n            {\n","            if let Ok(called) = called.await\n                && let Some(mind) = mind.upgrade()\n                && !mind.ended_by_them(&asked)\n            {\n                let mut asked = asked;\n                if let Some(look) = asked.before.last_mut() {\n                    look.by_itself = true;\n                }\n")
open(f,'w').write(s)
