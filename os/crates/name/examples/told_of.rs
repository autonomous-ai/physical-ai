//! `told_of FILE.scores...` (`scores_of`): what `pai-name` tells of a recording's scores against what the old bars
//! told. For each hearing at 0.9 and at 0.85, as [`Hearings`] has it: whether something at that bar is told at that very
//! step. And what is told at 0.9 where the old bar told nothing new.
use pai_name::said::{Hearings, Telling};
use std::time::{Duration, Instant};

fn main() -> std::io::Result<()> {
    for file in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&file)?;
        let scores: Vec<(f64, f32)> = text
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(at, score)| Some((at.parse().ok()?, score.parse().ok()?)))
            .collect();
        let start = Instant::now();
        for bar in [0.9, 0.85, 0.5] {
            let (mut old, mut telling) = (Hearings::new(bar), Telling::new(0.5));
            let (mut begun, mut told, mut missed, mut calls) = (0, 0, Vec::new(), 0);
            let (mut sure, mut over_by, mut old_over) = (false, Vec::new(), None);
            for &(at, score) in &scores {
                let now = start + Duration::from_secs_f64(at);
                let mut news = Vec::new();
                telling.score_of(score, now, now, &mut news);
                if old.score(score, now).is_some() {
                    old_over = Some(at);
                }
                let first = old.rising(now).is_some();
                begun += usize::from(first);
                let there = news.iter().any(|said| said.rising && said.score >= bar);
                told += usize::from(first && there);
                if first && !there {
                    missed.push((at, score));
                }
                for said in news {
                    let now_sure = said.score >= bar;
                    calls += usize::from(now_sure && !sure);
                    sure = said.rising && (sure || now_sure);
                    if !said.rising
                        && now_sure
                        && let Some(was) = old_over.take()
                    {
                        over_by.push(((at - was) * 1e3).round() as i64);
                    }
                }
            }
            over_by.sort_unstable();
            println!(
                "{} at {bar}: the old bar's hearings {begun}, told at that step {told}, not {missed:?}; hearings told as that sure {calls}; the last word later by ms, middle {:?} most {:?}",
                file.rsplit('/').next().unwrap_or(&file),
                over_by.get(over_by.len() / 2),
                over_by.last()
            );
        }
    }
    Ok(())
}
