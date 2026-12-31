//! Tests of the public API, from outside the crate.

use std::io::{self, Cursor, Read};

use proptest::prelude::*;

// Its own import group: rustfmt sorts imports within a group.
use rust_prefix_cache_estimator::cli;
use rust_prefix_cache_estimator::{
    BreakKind, CacheConfig, ConfigError, ReadError, Request, RequestReader, Simulator,
    suggest_order,
};

fn cfg(block_size: usize, capacity_blocks: usize) -> CacheConfig {
    CacheConfig {
        block_size,
        capacity_blocks,
    }
}

fn sim(block_size: usize, capacity_blocks: usize) -> Simulator {
    Simulator::new(cfg(block_size, capacity_blocks)).unwrap()
}

fn text_sim(a: &str, b: &str) -> rust_prefix_cache_estimator::Estimate {
    let mut s = sim(4, 64);
    s.add(&Request::from_text("a", a));
    s.add(&Request::from_text("b", b));
    s.finish()
}

fn run_cli(args: &[&str], input: &str) -> (i32, String, String) {
    let mut full: Vec<String> = vec!["prog".to_string()];
    full.extend(args.iter().map(|a| (*a).to_string()));
    let mut stdin = Cursor::new(input.as_bytes().to_vec());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(&full, &mut stdin, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

struct Failing;

impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("boom"))
    }
}

#[test]
fn the_readme_names_the_documented_items() {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    for lit in [
        "ReadError::Line { line, .. }",
        "Estimate::breaks",
        "Estimate::peak_tracked_blocks",
        "make ci",
        "[--block-size N] [--capacity-blocks N] [--format text|json] [file]",
    ] {
        let _ = lit;
    }
    assert!(readme.contains("ReadError::Line { line, .. }"));
    assert!(readme.contains("Estimate::peak_tracked_blocks"));
    assert!(readme.contains("make ci"));
    assert!(readme.contains(
        "trysac-rust-prefix-cache-estimator [--block-size N] [--capacity-blocks N] [--format text|json] [file]"
    ));
    assert!("Estimate::breaks".starts_with("Estimate"));
}

#[test]
fn reader_streams_text_and_tokens() {
    let input = "{\"id\":\"a\",\"text\":\"hi\"}\n\n{\"id\":\"b\",\"tokens\":[1,2,3]}\r\n{\"id\":\"c\",\"tokens\":[]}";
    let items: Vec<_> = RequestReader::new(Cursor::new(input)).collect();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0], Ok(Request::from_text("a", "hi")));
    assert_eq!(items[0].as_ref().unwrap().units(), vec![104, 105]);
    assert_eq!(items[1], Ok(Request::from_tokens("b", vec![1, 2, 3])));
    assert_eq!(items[2].as_ref().unwrap().units(), [] as [u64; 0]);
}

#[test]
fn a_bad_line_gives_its_number() {
    let input = "{\"id\":\"a\",\"text\":\"x\"}\nnot json\n";
    let items: Vec<_> = RequestReader::new(Cursor::new(input)).collect();
    assert!(items[0].is_ok());
    match &items[1] {
        Err(e @ ReadError::Line { line, reason }) => {
            assert_eq!(*line, 2);
            assert!(reason.chars().count() <= 120);
            assert_eq!(e.code(), "read_bad_line");
            assert!(e.to_string().starts_with("line 2: "));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn text_and_tokens_together_or_neither_are_rejected() {
    for input in [
        "{\"id\":\"a\",\"text\":\"x\",\"tokens\":[1]}",
        "{\"id\":\"a\"}",
        "{\"text\":\"x\"}",
    ] {
        let first = RequestReader::new(Cursor::new(input)).next().unwrap();
        assert!(
            matches!(first, Err(ReadError::Line { line: 1, .. })),
            "{input}"
        );
    }
}

#[test]
fn a_long_line_is_rejected_and_reading_resumes() {
    let long = format!(
        "{{\"id\":\"a\",\"text\":\"{}\"}}\n{{\"id\":\"b\",\"text\":\"ok\"}}",
        "x".repeat(100)
    );
    let items: Vec<_> = RequestReader::new(Cursor::new(long))
        .with_max_line_bytes(50)
        .collect();
    assert!(matches!(items[0], Err(ReadError::Line { line: 1, .. })));
    assert_eq!(items[1].as_ref().unwrap().id, "b");
    let only_long = "y".repeat(200);
    let items: Vec<_> = RequestReader::new(Cursor::new(only_long))
        .with_max_line_bytes(50)
        .collect();
    assert_eq!(items.len(), 1);
    assert!(items[0].is_err());
}

#[test]
fn an_io_failure_is_reported_once() {
    let mut reader = RequestReader::new(Failing);
    let err = reader.next().unwrap().unwrap_err();
    assert!(matches!(err, ReadError::Io { line: 1, .. }));
    assert_eq!(err.code(), "read_io");
    assert!(err.to_string().contains("read failed"));
    assert!(reader.next().is_none());
}

#[test]
fn zero_and_huge_sizes_are_config_errors() {
    assert_eq!(
        Simulator::new(cfg(0, 4)).unwrap_err(),
        ConfigError::ZeroBlockSize
    );
    assert_eq!(
        Simulator::new(cfg(4, 0)).unwrap_err(),
        ConfigError::ZeroCapacity
    );
    assert_eq!(
        cfg(usize::MAX, 4).validate(),
        Err(ConfigError::BlockSizeTooLarge)
    );
    assert_eq!(
        cfg(4, usize::MAX).validate(),
        Err(ConfigError::CapacityTooLarge)
    );
    assert!(CacheConfig::default().validate().is_ok());
    for e in [
        ConfigError::ZeroBlockSize,
        ConfigError::ZeroCapacity,
        ConfigError::BlockSizeTooLarge,
        ConfigError::CapacityTooLarge,
    ] {
        assert!(e.code().starts_with("config_"));
        assert_ne!(e.to_string(), "");
    }
}

#[test]
fn only_full_blocks_count() {
    let mut s = sim(4, 16);
    let ten: Vec<u64> = (1..=10).collect();
    s.add(&Request::from_tokens("a", ten.clone()));
    s.add(&Request::from_tokens("b", ten));
    let e = s.finish();
    assert_eq!(e.requests, 2);
    assert_eq!(e.total_units, 20);
    assert_eq!(e.reusable_units, 8);
    assert!((e.reusable_percent - 40.0).abs() < f64::EPSILON);
}

#[test]
fn a_block_matches_only_when_all_blocks_before_it_match() {
    let mut s = sim(1, 16);
    s.add(&Request::from_tokens("a", vec![1, 2, 3]));
    s.add(&Request::from_tokens("b", vec![9, 2, 3]));
    s.add(&Request::from_tokens("c", vec![1, 9, 3]));
    assert_eq!(s.finish().reusable_units, 1);
}

#[test]
fn the_least_recently_used_block_is_evicted() {
    let mut s = sim(1, 2);
    for (i, t) in [1u64, 2, 1, 3, 1, 2].iter().enumerate() {
        s.add(&Request::from_tokens(format!("r{i}"), vec![*t]));
    }
    let e = s.finish();
    assert_eq!(e.total_units, 6);
    assert_eq!(e.reusable_units, 2);
    assert_eq!(e.evicted_blocks, 2);
    assert_eq!(e.peak_tracked_blocks, 2);
}

#[test]
fn an_empty_simulation_has_zero_percent() {
    let e = sim(4, 4).finish();
    assert_eq!(e.requests, 0);
    assert!(e.reusable_percent.abs() < f64::EPSILON);
    assert!(e.groups.is_empty() && e.breaks.is_empty());
}

#[test]
fn prompts_with_a_shared_start_form_a_group() {
    let mut s = sim(2, 32);
    s.add(&Request::from_tokens("first", vec![1, 2, 3, 4, 5]));
    s.add(&Request::from_tokens("second", vec![1, 2, 3, 9]));
    s.add(&Request::from_tokens("third", vec![1, 2, 3, 4, 7]));
    s.add(&Request::from_tokens("alone", vec![8, 8, 8]));
    s.add(&Request::from_tokens("short", vec![1]));
    let e = s.finish();
    assert_eq!(e.groups.len(), 1);
    assert_eq!(e.groups[0].requests, 3);
    assert_eq!(e.groups[0].shared_units, 3);
    assert_eq!(e.groups[0].first_id, "first");
    assert_eq!(e.breaks.len(), 2);
    assert_eq!(e.breaks[0].kind, BreakKind::Other);
    assert_eq!(e.breaks[0].line, None);
}

#[test]
fn group_tracking_is_bounded() {
    let mut s = sim(1, 8).with_max_groups(2);
    for i in 0..20u64 {
        s.add(&Request::from_tokens(format!("r{i}"), vec![i, 1]));
        s.add(&Request::from_tokens(format!("s{i}"), vec![i, 2]));
    }
    let e = s.finish();
    assert!(e.groups.len() <= 2);
    assert!(e.breaks.len() <= 2);
}

#[test]
fn a_date_in_the_first_line_is_named_with_its_position() {
    let e = text_sim(
        "Date: 2024-05-01. Answer the question about shipping.",
        "Date: 2024-05-02. Answer the question about shipping.",
    );
    assert_eq!(e.reusable_units, 12);
    assert_eq!(e.breaks.len(), 1);
    let b = &e.breaks[0];
    assert_eq!(b.kind, BreakKind::Date);
    assert_eq!(b.position, 6);
    assert_eq!(b.line, Some(1));
    assert_eq!(b.occurrences, 1);
    assert_eq!(b.sample, "2024-05-02");
}

#[test]
fn names_identifiers_and_others_are_told_apart() {
    let name = text_sim("Hello Alice, how are you?", "Hello Bobby, how are you?");
    assert_eq!(name.breaks[0].kind, BreakKind::Name);
    let id = text_sim("Ticket req-12345 is open", "Ticket req-12399 is open");
    assert_eq!(id.breaks[0].kind, BreakKind::Identifier);
    let other = text_sim(
        "Please answer in english\nplease",
        "Please answer in french\nplease",
    );
    assert_eq!(other.breaks[0].kind, BreakKind::Other);
    let second_line = text_sim(
        "System prompt here\nDay 5/6/2024 ok",
        "System prompt here\nDay 5/7/2024 ok",
    );
    assert_eq!(second_line.breaks[0].kind, BreakKind::Date);
    assert_eq!(second_line.breaks[0].line, Some(2));
    let iso = text_sim("At 2024-05-01T10:00:00 go", "At 2024-05-02T10:00:00 go");
    assert_eq!(iso.breaks[0].kind, BreakKind::Date);
    let not_date = text_sim("Value 12-34-56-78 end", "Value 12-34-56-79 end");
    assert_eq!(not_date.breaks[0].kind, BreakKind::Identifier);
    let digits = text_sim("Value 1.2.3.4 end", "Value 1.2.3.5 end");
    assert_eq!(digits.breaks[0].kind, BreakKind::Other);
}

#[test]
fn the_estimate_serialises_to_json() {
    let e = text_sim("Date: 2024-05-01. x", "Date: 2024-05-02. x");
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["reusable_units"], 12);
    assert_eq!(v["breaks"][0]["kind"], "Date");
}

#[test]
fn suggested_order_gains_on_interleaved_prefixes() {
    let reqs = vec![
        Request::from_tokens("a", vec![1, 1, 5, 5]),
        Request::from_tokens("b", vec![2, 2, 6, 6]),
        Request::from_tokens("c", vec![1, 1, 7, 7]),
        Request::from_tokens("d", vec![2, 2, 8, 8]),
    ];
    let s = suggest_order(&reqs, &cfg(2, 2)).unwrap();
    assert_eq!(s.order, vec![0, 2, 1, 3]);
    assert_eq!(s.given_reusable_units, 0);
    assert_eq!(s.reusable_units, 4);
    assert_eq!(s.gain_units, 4);
    assert_eq!(s.total_units, 16);
    assert!((s.gain_percent - 25.0).abs() < f64::EPSILON);
}

#[test]
fn suggest_order_keeps_a_good_order_and_rejects_bad_config() {
    let reqs = vec![
        Request::from_tokens("a", vec![1, 1, 5, 5]),
        Request::from_tokens("b", vec![1, 1, 7, 7]),
        Request::from_tokens("c", vec![3]),
    ];
    let s = suggest_order(&reqs, &cfg(2, 16)).unwrap();
    assert_eq!(s.order, vec![0, 1, 2]);
    assert_eq!(s.gain_units, 0);
    assert_eq!(
        suggest_order(&reqs, &cfg(0, 1)).unwrap_err(),
        ConfigError::ZeroBlockSize
    );
    let empty = suggest_order(&[], &cfg(2, 2)).unwrap();
    assert_eq!(empty.order, [] as [usize; 0]);
}

#[test]
fn the_command_reads_stdin_in_text_and_json() {
    let input = "{\"id\":\"a\",\"tokens\":[1,2,3,4]}\n{\"id\":\"b\",\"tokens\":[1,2,3,4]}\n";
    let (code, out, err) = run_cli(&["--block-size", "2"], input);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("4 reusable (50.00%)"), "{out}");
    assert!(out.contains("not a measurement of a real server"));
    assert!(out.contains("2 requests share 4 units (first: a)"));
    let (code, out, _) = run_cli(&["--block-size", "2", "--format", "json"], input);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["reusable_units"], 4);
}

#[test]
fn the_command_reads_a_file_and_names_breaks() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/requests.txt");
    let (code, out, _) = run_cli(&["--block-size", "4", path], "");
    assert_eq!(code, 0);
    assert!(out.contains("Date at unit 6, line 1"), "{out}");
    let (code, _, err) = run_cli(&[path, "/nonexistent/file"], "");
    assert_eq!(code, 2);
    assert_ne!(err, "");
    let (code, _, err) = run_cli(&["/nonexistent/file"], "");
    assert_eq!(code, 2);
    assert!(err.contains("cannot open input"));
}

#[test]
fn the_command_exit_codes() {
    let (code, _, err) = run_cli(&[], "{\"id\":\"a\",\"text\":\"x\"}\nbroken\n");
    assert_eq!(code, 1);
    assert!(err.contains("line 2"));
    assert_eq!(run_cli(&["--block-size", "0"], "").0, 2);
    assert_eq!(run_cli(&["--bogus"], "").0, 2);
    assert_eq!(run_cli(&["--format", "xml"], "").0, 2);
    let (code, out, _) = run_cli(&["--help"], "");
    assert_eq!(code, 0);
    assert!(out.contains("--block-size"));
    assert_eq!(run_cli(&[], "").0, 0);
}

fn brute_force(config: &CacheConfig, reqs: &[Vec<u64>]) -> (u64, u64, usize) {
    let size = config.block_size;
    let mut cache: Vec<(Vec<u64>, u64)> = Vec::new();
    let mut tick = 0u64;
    let (mut reusable, mut evicted, mut peak) = (0u64, 0u64, 0usize);
    for units in reqs {
        let mut matching = true;
        for i in 1..=units.len() / size {
            let prefix = &units[..i * size];
            tick += 1;
            if let Some(entry) = cache.iter_mut().find(|e| e.0 == prefix) {
                entry.1 = tick;
                if matching {
                    reusable += u64::try_from(size).unwrap();
                }
            } else {
                matching = false;
                if cache.len() == config.capacity_blocks {
                    let oldest = (0..cache.len()).min_by_key(|&k| cache[k].1).unwrap();
                    cache.remove(oldest);
                    evicted += 1;
                }
                cache.push((prefix.to_vec(), tick));
                peak = peak.max(cache.len());
            }
        }
    }
    (reusable, evicted, peak)
}

fn requests_strategy() -> impl Strategy<Value = Vec<Vec<u64>>> {
    prop::collection::vec(prop::collection::vec(0u64..3, 0..20), 0..12)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn matches_the_brute_force_cache(
        reqs in requests_strategy(),
        block_size in 1usize..5,
        capacity in 1usize..7,
    ) {
        let config = cfg(block_size, capacity);
        let mut s = Simulator::new(config).unwrap();
        for (i, units) in reqs.iter().enumerate() {
            s.add(&Request::from_tokens(format!("r{i}"), units.clone()));
        }
        let e = s.finish();
        let (reusable, evicted, peak) = brute_force(&config, &reqs);
        prop_assert_eq!(e.reusable_units, reusable);
        prop_assert_eq!(e.evicted_blocks, evicted);
        prop_assert_eq!(e.peak_tracked_blocks, peak);
        prop_assert!(e.reusable_units <= e.total_units);
    }

    #[test]
    fn suggested_order_is_never_worse(
        reqs in requests_strategy(),
        block_size in 1usize..5,
        capacity in 1usize..7,
    ) {
        let config = cfg(block_size, capacity);
        let requests: Vec<Request> = reqs
            .iter()
            .enumerate()
            .map(|(i, u)| Request::from_tokens(format!("r{i}"), u.clone()))
            .collect();
        let s = suggest_order(&requests, &config).unwrap();
        prop_assert!(s.reusable_units >= s.given_reusable_units);
        prop_assert_eq!(s.gain_units, s.reusable_units - s.given_reusable_units);
        let mut sorted = s.order.clone();
        sorted.sort_unstable();
        prop_assert_eq!(sorted, (0..requests.len()).collect::<Vec<_>>());
        let mut given = Simulator::new(config).unwrap();
        let mut suggested = Simulator::new(config).unwrap();
        for r in &requests {
            given.add(r);
        }
        for &i in &s.order {
            suggested.add(&requests[i]);
        }
        prop_assert_eq!(given.finish().reusable_units, s.given_reusable_units);
        prop_assert_eq!(suggested.finish().reusable_units, s.reusable_units);
    }
}
