//! Tests of the level editor's first slice: round trips, painting, bounds,
//! versions and the command line. The levels are the starter levels of the
//! default asset set and small synthetic ones; no corpus level is used.

use level_editor::{tile_code, Document, EditError, IoStatus, VersionProfile, SIZE};
use std::path::{Path, PathBuf};
use std::process::Command;

fn starter(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/default/levels")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("seihai-level-editor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn row(y: usize, ids: &[u16]) -> String {
    let data: String = ids
        .iter()
        .map(|&t| String::from_utf8(tile_code(t).to_vec()).unwrap())
        .collect();
    format!("BOARD 0 {y} {} 0 {data}\n", ids.len())
}

/// A small level that uses every awkward case of the format: comments, a
/// BOARD-looking line inside an NPC script, HEIGHTS, links, signs, chests,
/// baddies, partial and skipped rows, a row with a layer, unordered rows.
fn synthetic() -> String {
    let mut s = String::from("GLEVNW01\n// a comment\n");
    s.push_str(&row(3, &[1; 64]));
    s.push_str("BOARD 10 2 4 0 AEAFAGAH\n"); // partial row at x = 10
    s.push_str("BOARD 62 5 4 0 AAAAAAAA\n"); // x + w > 64: skipped
    s.push_str("BOARD 0 70 2 0 AAAA\n"); // y out of range: skipped
    s.push_str("BOARD 0 6 3 0 AAAA\n"); // too short: skipped
    s.push_str("BOARD 4 7 3 1 BAB!BC\n"); // layer 1 is still placed; '!' ends the row
    s.push_str("LINK other.nw 63 20 1 2 playerx playery\n");
    s.push_str("NPC image.png 12.5 30\n// inside a script:\nBOARD 0 0 64 0 not-a-row\nsetimg x.png;\nNPCEND\n");
    s.push_str("SIGN 3 4\nhello\nSIGNEND\nCHEST 5 6 1 -1\n");
    s.push_str("BADDY 8 9 0\none\ntwo\nthree\nBADDYEND\n");
    s.push_str("HEIGHTS\n0,1,2\nHEIGHTSEND\n");
    s.push_str(&row(0, &[7; 64]));
    s
}

fn non_board_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    // BOARD lines outside a block only; NPC blocks may contain a BOARD-looking line.
    let text = String::from_utf8_lossy(bytes).into_owned();
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if inside {
            out.push(line.as_bytes().to_vec());
            inside = !t.ends_with("END");
        } else if t.starts_with("NPC ")
            || t.starts_with("SIGN ")
            || t.starts_with("BADDY ")
            || t == "HEIGHTS"
        {
            out.push(line.as_bytes().to_vec());
            inside = true;
        } else if !t.starts_with("BOARD ") {
            out.push(line.as_bytes().to_vec());
        }
    }
    out
}

#[test]
fn untouched_starter_levels_round_trip_byte_for_byte() {
    for name in ["new1.nw", "new2.nw"] {
        let original = std::fs::read(starter(name)).unwrap();
        let doc = Document::parse(&original).unwrap();
        assert!(!doc.is_modified());
        assert_eq!(doc.to_bytes(), original, "{name} through to_bytes");
        let out = scratch(&format!("rt-{name}"));
        Document::open(&starter(name)).unwrap().save(&out).unwrap();
        assert_eq!(
            std::fs::read(&out).unwrap(),
            original,
            "{name} through save"
        );
        let s = doc.summary();
        assert_eq!(s.rows_placed, 64, "{name} has 64 board rows");
        assert_eq!(s.rows_skipped, 0);
    }
}

#[test]
fn starter_summary_matches_what_seihai_reads() {
    let data = std::fs::read(starter("new1.nw")).unwrap();
    let doc = Document::parse(&data).unwrap();
    let level = seihai_core::assets::Level::parse(&String::from_utf8_lossy(&data)).unwrap();
    assert_eq!(doc.summary().npcs, level.npcs.len());
    assert_eq!(doc.summary().links, level.links.len());
    assert_eq!(doc.summary().signs, level.signs.len());
    assert_eq!(doc.summary().chests, level.chests.len());
    assert_eq!(doc.summary().baddies, level.baddies.len());
    for (x, y) in [(0, 0), (5, 2), (63, 63), (10, 40), (33, 17)] {
        assert_eq!(
            doc.tile(x, y),
            level.tile_id_at(x as i32, y as i32),
            "tile ({x}, {y})"
        );
    }
}

#[test]
fn synthetic_level_round_trips_in_every_line_ending_and_ending() {
    let lf = synthetic();
    let crlf = lf.replace('\n', "\r\n");
    let no_final = lf.trim_end_matches('\n').to_string();
    for (what, text) in [
        ("lf", lf.clone()),
        ("crlf", crlf),
        ("no final newline", no_final),
    ] {
        let doc = Document::parse(text.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes(), text.as_bytes(), "{what}");
    }
}

#[test]
fn board_rows_follow_the_text_reader_rules() {
    let doc = Document::parse(synthetic().as_bytes()).unwrap();
    let s = doc.summary();
    // placed: row 3, the partial row at y 2, the layer 1 row at y 7, the final row 0
    assert_eq!(
        (s.rows_placed, s.rows_skipped, s.rows_other_layer),
        (4, 3, 1)
    );
    assert_eq!(
        (s.links, s.signs, s.chests, s.baddies, s.npcs, s.heights),
        (1, 1, 1, 1, 1, true)
    );
    assert_eq!(doc.tile(0, 3), Some(1));
    assert_eq!(doc.tile(10, 2), Some(4)); // "AE"
    assert_eq!(doc.tile(13, 2), Some(7)); // "AH"
    assert_eq!(doc.tile(14, 2), Some(0));
    assert_eq!(doc.tile(0, 6), Some(0), "the short row was skipped");
    assert_eq!(
        doc.tile(62, 5),
        Some(0),
        "the row that left the board was skipped"
    );
    assert_eq!(
        doc.tile(4, 7),
        Some(64),
        "layer 1 is placed like layer 0; 'BA' is 1 * 64 + 0"
    );
    assert_eq!(
        doc.tile(5, 7),
        Some(0),
        "'B!' holds an invalid character and ends the row"
    );
    assert_eq!(doc.tile(6, 7), Some(0));
    // the later row 0 overwrites nothing else; row 0 is all 7
    assert!((0..64).all(|x| doc.tile(x, 0) == Some(7)));
    // the BOARD-looking line inside the NPC script was not a board row
    assert_eq!(doc.summary().rows_skipped, 3);
}

#[test]
fn painting_changes_only_the_rectangle_and_keeps_every_other_line() {
    let original = synthetic();
    let mut doc = Document::parse(original.as_bytes()).unwrap();
    let before: Vec<Vec<u16>> = (0..SIZE).map(|y| doc.row(y).unwrap().to_vec()).collect();
    let changed = doc.paint(20, 30, 5, 4, 1234).unwrap();
    assert_eq!(changed, 20);
    assert!(doc.is_modified());
    for (y, row) in before.iter().enumerate() {
        for (x, value) in row.iter().enumerate() {
            let inside = (20..25).contains(&x) && (30..34).contains(&y);
            let want = if inside { 1234 } else { *value };
            assert_eq!(doc.tile(x, y), Some(want), "({x}, {y})");
        }
    }
    let bytes = doc.to_bytes();
    // everything that is not a board row is untouched, in order
    assert_eq!(
        non_board_lines(&bytes),
        non_board_lines(original.as_bytes())
    );
    // the saved file reads back to the same board, as 64 canonical layer-0 rows
    // and the one layer-1 tile kept as a layer-1 run
    let again = Document::parse(&bytes).unwrap();
    assert_eq!(again.summary().rows_placed, 65);
    assert_eq!(again.summary().rows_other_layer, 1);
    assert_eq!(again.summary().rows_skipped, 0);
    assert_eq!(again.layer_tile(1, 4, 7), Some(64));
    assert!(String::from_utf8_lossy(&bytes).contains("\nBOARD 4 7 1 1 BA\n"));
    for y in 0..SIZE {
        assert_eq!(again.row(y), doc.row(y), "row {y}");
    }
    // and they sit where the first old BOARD row was: after the comment line
    let text = String::from_utf8(bytes).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(&lines[..2], &["GLEVNW01", "// a comment"]);
    assert!(lines[2].starts_with("BOARD 0 0 64 0 AH"));
    assert!(lines[3].starts_with("BOARD 0 1 64 0 "));
}

#[test]
fn seihai_reads_what_the_editor_saved() {
    let mut doc = Document::open(&starter("new1.nw")).unwrap();
    doc.paint(2, 3, 10, 6, 0x5A5).unwrap();
    let out = scratch("seihai-reads.nw");
    doc.save(&out).unwrap();
    let level = seihai_core::assets::Level::load(&out).unwrap();
    for y in 0..64 {
        for x in 0..64 {
            let want = if (2..12).contains(&x) && (3..9).contains(&y) {
                0x5A5
            } else {
                Document::open(&starter("new1.nw"))
                    .unwrap()
                    .tile(x, y)
                    .unwrap()
            };
            assert_eq!(
                level.tile_id_at(x as i32, y as i32),
                Some(want),
                "({x}, {y})"
            );
        }
    }
    // links, signs, chests and NPCs survive
    let orig = seihai_core::assets::Level::load(starter("new1.nw")).unwrap();
    assert_eq!(
        (
            level.links.len(),
            level.signs.len(),
            level.chests.len(),
            level.npcs.len()
        ),
        (
            orig.links.len(),
            orig.signs.len(),
            orig.chests.len(),
            orig.npcs.len()
        )
    );
}

#[test]
fn painting_back_the_old_tiles_restores_the_starter_bytes() {
    // the starter is in the writer's canonical shape, so a change and its undo are byte-stable
    for name in ["new1.nw", "new2.nw"] {
        let original = std::fs::read(starter(name)).unwrap();
        let mut doc = Document::parse(&original).unwrap();
        let old = doc.tile(7, 9).unwrap();
        doc.paint(7, 9, 1, 1, (old as u32 + 1) % 4096).unwrap();
        assert_ne!(doc.to_bytes(), original);
        doc.paint(7, 9, 1, 1, old as u32).unwrap();
        assert!(doc.is_modified());
        assert_eq!(doc.to_bytes(), original, "{name}");
    }
}

#[test]
fn painting_the_tile_that_is_already_there_changes_nothing() {
    let original = synthetic();
    let mut doc = Document::parse(original.as_bytes()).unwrap();
    assert_eq!(doc.paint(0, 0, 64, 1, 7).unwrap(), 0);
    assert!(!doc.is_modified());
    assert_eq!(doc.to_bytes(), original.as_bytes());
}

#[test]
fn flood_fill_replaces_the_connected_region_only() {
    // a 3 x 3 block of tile 5 at (10, 10), and the same tile at (15, 10) with a gap
    let mut s = String::from("GLEVNW01\n");
    let mut ids = vec![0u16; 64];
    ids[10..13].fill(5);
    ids[15] = 5;
    s.push_str(&row(10, &ids));
    ids[15] = 0;
    s.push_str(&row(11, &ids));
    s.push_str(&row(12, &ids));
    let original = s.clone();
    let mut doc = Document::parse(s.as_bytes()).unwrap();

    // filling with the tile already there changes nothing and keeps the bytes
    assert_eq!(doc.flood_fill(11, 11, 5).unwrap(), 0);
    assert!(!doc.is_modified());
    assert_eq!(doc.to_bytes(), original.as_bytes());

    let changed = doc.flood_fill(11, 11, 99).unwrap();
    assert_eq!(changed, 9, "the 3 x 3 block is one region");
    assert!(doc.is_modified());
    for y in 10..13 {
        for x in 10..13 {
            assert_eq!(doc.tile(x, y), Some(99), "({x}, {y})");
        }
    }
    assert_eq!(
        doc.tile(15, 10),
        Some(5),
        "a same-tile cell across a gap is not filled"
    );
    assert_eq!(doc.tile(9, 10), Some(0));
    assert_eq!(doc.tile(13, 10), Some(0));

    let bytes = doc.to_bytes();
    assert_eq!(
        non_board_lines(&bytes),
        non_board_lines(original.as_bytes())
    );
    let again = Document::parse(&bytes).unwrap();
    for y in 0..SIZE {
        assert_eq!(again.row(y), doc.row(y), "row {y}");
    }
}

#[test]
fn flood_fill_untouched_starter_stays_byte_identical() {
    for name in ["new1.nw", "new2.nw"] {
        let original = std::fs::read(starter(name)).unwrap();
        let mut doc = Document::parse(&original).unwrap();
        let seed = doc.tile(0, 0).unwrap();
        assert_eq!(doc.flood_fill(0, 0, seed as u32).unwrap(), 0);
        assert!(!doc.is_modified());
        assert_eq!(doc.to_bytes(), original, "{name}");
    }
}

#[test]
fn flood_fill_layer1_and_bounds() {
    let mut doc = Document::parse(b"GLEVNW01\n").unwrap();
    doc.paint_layer(1, 2, 2, 3, 3, Some(7)).unwrap();
    doc.paint_layer(1, 6, 2, 1, 1, Some(7)).unwrap();
    assert_eq!(doc.flood_fill_layer(1, 3, 3, Some(42)).unwrap(), 9);
    for y in 2..5 {
        for x in 2..5 {
            assert_eq!(doc.layer_tile(1, x, y), Some(42));
        }
    }
    assert_eq!(doc.layer_tile(1, 6, 2), Some(7));
    assert_eq!(
        doc.flood_fill_layer(1, 0, 0, Some(1)).unwrap(),
        SIZE * SIZE - 10,
        "empty layer-1 cells are one region"
    );
    assert!(matches!(
        doc.flood_fill(64, 0, 1),
        Err(EditError::Bounds(_))
    ));
    assert_eq!(doc.flood_fill(0, 0, 4096), Err(EditError::TileRange(4096)));
    assert!(matches!(
        doc.flood_fill_layer(0, 0, 0, None),
        Err(EditError::Bounds(_))
    ));
}

#[test]
fn bounds_and_id_range_are_checked_and_nothing_changes_on_error() {
    let original = synthetic();
    let mut doc = Document::parse(original.as_bytes()).unwrap();
    let cases: [(usize, usize, usize, usize, u32); 7] = [
        (60, 0, 5, 1, 1),  // x + w = 65
        (0, 60, 1, 5, 1),  // y + h = 65
        (64, 0, 1, 1, 1),  // x outside
        (0, 64, 1, 1, 1),  // y outside
        (0, 0, 0, 1, 1),   // empty
        (0, 0, 1, 0, 1),   // empty
        (0, 0, 65, 65, 1), // too big
    ];
    for (x, y, w, h, t) in cases {
        let err = doc.paint(x, y, w, h, t).unwrap_err();
        assert!(
            matches!(err, EditError::Bounds(_)),
            "{x} {y} {w} {h}: {err}"
        );
    }
    assert_eq!(doc.paint(0, 0, 1, 1, 4096), Err(EditError::TileRange(4096)));
    assert_eq!(
        doc.paint(0, 0, 1, 1, u32::MAX),
        Err(EditError::TileRange(u32::MAX))
    );
    assert!(EditError::TileRange(5000).to_string().contains("0 to 4095"));
    assert!(!doc.is_modified());
    assert_eq!(doc.to_bytes(), original.as_bytes());
    // the corners and the largest id are fine
    assert_eq!(doc.paint(63, 63, 1, 1, 4095).unwrap(), 1);
    assert_eq!(doc.paint(0, 0, 64, 64, 4095).unwrap(), 64 * 64 - 1);
}

#[test]
fn every_tile_id_survives_a_save_and_read() {
    let mut doc = Document::parse(b"GLEVNW01\n").unwrap();
    // the file has no BOARD row: the board is written right after the header
    for id in 0..4096u32 {
        doc.paint((id % 64) as usize, (id / 64) as usize, 1, 1, id)
            .unwrap();
    }
    let bytes = doc.to_bytes();
    assert!(bytes.starts_with(b"GLEVNW01\nBOARD 0 0 64 0 AAAB"));
    let again = Document::parse(&bytes).unwrap();
    let level = seihai_core::assets::Level::parse(&String::from_utf8(bytes).unwrap()).unwrap();
    for id in 0..4096u32 {
        let (x, y) = ((id % 64) as usize, (id / 64) as usize);
        assert_eq!(again.tile(x, y), Some(id as u16));
        assert_eq!(
            level.tile_id_at(x as i32, y as i32),
            Some(id as u16),
            "seihai reads id {id}"
        );
    }
}

#[test]
fn header_only_without_newline_gets_a_board_after_it() {
    let mut doc = Document::parse(b"GLEVNW01").unwrap();
    doc.paint(0, 0, 1, 1, 1).unwrap();
    let text = String::from_utf8(doc.to_bytes()).unwrap();
    assert!(text.starts_with("GLEVNW01\nBOARD 0 0 64 0 AB"));
}

#[test]
fn crlf_levels_stay_crlf_after_a_paint() {
    let text = synthetic().replace('\n', "\r\n");
    let mut doc = Document::parse(text.as_bytes()).unwrap();
    doc.paint(1, 1, 2, 2, 9).unwrap();
    let out = String::from_utf8(doc.to_bytes()).unwrap();
    assert!(
        out.matches('\n').count() == out.matches("\r\n").count(),
        "every new line ends with CRLF"
    );
}

#[test]
fn unknown_and_missing_files_are_errors() {
    assert!(matches!(
        Document::parse(b"hello\n"),
        Err(EditError::NotText(_))
    ));
    assert!(matches!(Document::parse(b""), Err(EditError::NotText(_))));
    assert!(matches!(
        Document::open(Path::new("/nonexistent/x.nw")),
        Err(EditError::Io(_))
    ));
    // Unknown magic is refused.
    let err = Document::parse(b"NOTALEVEL").unwrap_err();
    assert!(err.to_string().contains("not a"), "{err}");
}

#[test]
fn version_profile_picker_lists_formats_and_keeps_text_ready() {
    assert_eq!(VersionProfile::parse("2.22"), Ok(VersionProfile::TextNw222));
    assert_eq!(VersionProfile::parse("2.17"), Ok(VersionProfile::TextNw217));
    assert_eq!(
        VersionProfile::parse("2.17.1"),
        Ok(VersionProfile::TextNw217)
    );
    assert_eq!(VersionProfile::ALL[0], VersionProfile::DEFAULT);
    assert_eq!(VersionProfile::DEFAULT, VersionProfile::TextNw222);
    assert!(VersionProfile::TextNw222.io_ready());
    assert_eq!(VersionProfile::TextNw222.io_status(), IoStatus::Ready);
    assert_eq!(VersionProfile::WORKING, VersionProfile::ALL);

    for (text, want) in [
        ("GR-V1.03", VersionProfile::GrV103),
        ("gr-v1.05", VersionProfile::GrV105),
        ("Z3-V1.04", VersionProfile::Z3V104),
        ("GLEVNW01", VersionProfile::TextNw222),
        ("graal", VersionProfile::GrV103),
        ("zelda", VersionProfile::Z3V104),
    ] {
        assert_eq!(VersionProfile::parse(text), Ok(want), "{text}");
        assert!(!want.label().is_empty());
        assert!(!want.extension().is_empty());
        assert!(!want.magic().is_empty());
    }

    for p in [
        VersionProfile::GrV100,
        VersionProfile::GrV103,
        VersionProfile::GrV105,
        VersionProfile::Z3V104,
    ] {
        assert!(p.io_ready(), "{}", p.name());
        assert_eq!(p.io_status(), IoStatus::Ready);
        assert!(p.require_io_ready().is_ok());
    }

    assert_eq!(
        VersionProfile::detect(b"GR-V1.05xxxx"),
        Some(VersionProfile::GrV105)
    );
    assert_eq!(
        VersionProfile::detect(b"GLEVNW01\n"),
        Some(VersionProfile::TextNw222)
    );
    assert_eq!(VersionProfile::detect(b"nope"), None);

    for v in ["2.05", "2.31", "2.04", "2.00", "1.41", "2.12"] {
        let msg = VersionProfile::parse(v).unwrap_err().to_string();
        assert!(
            msg.contains("not yet supported") && msg.contains(v),
            "{v}: {msg}"
        );
    }
    assert!(VersionProfile::parse("2.05")
        .unwrap_err()
        .to_string()
        .contains("HEIGHTS"));
    assert!(VersionProfile::parse("banana")
        .unwrap_err()
        .to_string()
        .contains("unknown profile"));
}

#[test]
fn every_profile_opens_text_levels_by_magic() {
    let path = starter("new1.nw");
    let original = std::fs::read(&path).unwrap();
    for profile in [
        VersionProfile::TextNw222,
        VersionProfile::TextNw217,
        VersionProfile::GrV103,
        VersionProfile::GrV105,
        VersionProfile::Z3V104,
    ] {
        let doc = Document::open_with_profile(&path, profile).unwrap();
        assert_eq!(doc.to_bytes(), original);
        assert!(!doc.is_binary());
    }
}

// ---- the command line ----

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_level-editor"))
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn cli_list_shows_a_summary_and_a_row_dump() {
    let f = starter("new1.nw");
    let f = f.to_str().unwrap();
    let out = run(&["list", f]);
    assert!(out.status.success());
    let t = text(&out.stdout);
    assert!(
        t.contains("profile 2.22") && t.contains("BOARD rows placed 64, skipped 0"),
        "{t}"
    );
    assert!(t.contains("signs 1") && t.contains("distinct ids"), "{t}");
    // no subcommand: the same as list
    assert_eq!(text(&run(&[f]).stdout), t);
    let rows = text(&run(&["list", f, "--rows"]).stdout);
    let dump: Vec<&str> = rows.lines().filter(|l| l.len() > 190).collect();
    assert_eq!(dump.len(), 64, "one line per board row");
    let doc = Document::open(&starter("new1.nw")).unwrap();
    let first: Vec<String> = doc
        .row(0)
        .unwrap()
        .iter()
        .map(|t| format!("{t:03X}"))
        .collect();
    assert_eq!(dump[0], format!(" 0: {}", first.join(" ")));
}

#[test]
fn cli_fill_floods_a_region_and_leaves_the_input_alone() {
    let input = scratch("cli-fill-in.nw");
    let mut ids = vec![0u16; 64];
    ids[1..4].fill(3);
    let mut level = String::from("GLEVNW01\n");
    level.push_str(&row(1, &ids));
    level.push_str(&row(2, &ids));
    std::fs::write(&input, &level).unwrap();
    let before = std::fs::read(&input).unwrap();
    let out_path = scratch("cli-fill-out.nw");
    let out = run(&[
        "fill",
        input.to_str().unwrap(),
        "2",
        "1",
        "88",
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("tiles changed"));
    assert_eq!(std::fs::read(&input).unwrap(), before);
    let doc = Document::open(&out_path).unwrap();
    assert_eq!(doc.tile(1, 1), Some(88));
    assert_eq!(doc.tile(3, 2), Some(88));
    assert_eq!(doc.tile(0, 1), Some(0));
    // same tile again: file written unchanged
    let same = scratch("cli-fill-same.nw");
    let out = run(&[
        "fill",
        out_path.to_str().unwrap(),
        "2",
        "1",
        "88",
        "--out",
        same.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("0 tiles changed"));
    assert_eq!(
        std::fs::read(&same).unwrap(),
        std::fs::read(&out_path).unwrap()
    );
}

#[test]
fn cli_paint_writes_a_new_file_and_leaves_the_input_alone() {
    let input = starter("new1.nw");
    let before = std::fs::read(&input).unwrap();
    let out_path = scratch("cli-paint.nw");
    let out = run(&[
        "paint",
        input.to_str().unwrap(),
        "4",
        "5",
        "3",
        "2",
        "0x1F0",
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("tiles changed"));
    assert_eq!(std::fs::read(&input).unwrap(), before);
    let doc = Document::open(&out_path).unwrap();
    assert_eq!(doc.tile(4, 5), Some(0x1F0));
    assert_eq!(doc.tile(6, 6), Some(0x1F0));
    assert_ne!(doc.tile(7, 6), Some(0x1F0));
    // in place, on a copy in a folder of its own: other tests save into
    // the shared scratch folder at the same time, and each save writes a
    // short-lived temporary file there
    let own = scratch("cli-inplace");
    std::fs::create_dir_all(&own).unwrap();
    let copy = own.join("cli-inplace.nw");
    std::fs::copy(&input, &copy).unwrap();
    assert!(run(&[
        "paint",
        copy.to_str().unwrap(),
        "0",
        "0",
        "1",
        "1",
        "77",
        "--in-place"
    ])
    .status
    .success());
    assert_eq!(Document::open(&copy).unwrap().tile(0, 0), Some(77));
    // no temporary file is left behind
    let leftovers = std::fs::read_dir(copy.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
}

#[test]
fn cli_save_of_an_untouched_level_is_identical() {
    let input = starter("new2.nw");
    let out_path = scratch("cli-save.nw");
    let out = run(&[
        "save",
        input.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    assert!(out.status.success());
    assert_eq!(
        std::fs::read(&out_path).unwrap(),
        std::fs::read(&input).unwrap()
    );
}

#[test]
fn cli_errors_are_clear_and_exit_non_zero() {
    let f = starter("new1.nw");
    let f = f.to_str().unwrap();
    let o = scratch("cli-never.nw");
    let o = o.to_str().unwrap();
    let cases: [(Vec<&str>, &str); 7] = [
        (
            vec!["paint", f, "60", "0", "5", "1", "1", "--out", o],
            "leaves the 64 x 64 board",
        ),
        (
            vec!["paint", f, "0", "0", "1", "1", "4096", "--out", o],
            "out of range",
        ),
        (
            vec!["paint", f, "0", "0", "1", "1", "-3", "--out", o],
            "whole number",
        ),
        (
            vec!["paint", f, "0", "0", "1", "1", "1"],
            "--out FILE or --in-place",
        ),
        (vec!["--version", "2.05", "list", f], "not yet supported"),
        (vec!["--version", "2.31", "list", f], "not yet supported"),
        (vec!["list", "/nonexistent/level.nw"], "cannot read"),
    ];
    for (args, want) in cases {
        let out = run(&args);
        assert!(!out.status.success(), "{args:?}");
        assert!(
            text(&out.stderr).contains(want),
            "{args:?}: {}",
            text(&out.stderr)
        );
    }
    assert!(!Path::new(o).exists(), "a failed paint writes nothing");
    // ready profiles are named; binary ones list a text file without parking
    assert!(text(&run(&["--version", "2.17.1", "list", f]).stdout).contains("profile 2.17.1"));
    assert!(text(&run(&["--profile", "2.22", "list", f]).stdout).contains("profile 2.22"));
    assert!(run(&["--profile", "GR-V1.05", "list", f]).status.success());
    assert!(run(&["--version", "GR-V1.03", "list", f]).status.success());
    let versions = text(&run(&["versions"]).stdout);
    assert!(versions.starts_with("2.22  [ready]"), "{versions}");
    assert!(versions.contains("GR-V1.05  [ready]"), "{versions}");
    assert!(versions.contains("Z3-V1.04  [ready]"), "{versions}");
}

#[test]
fn cli_paint_and_fill_reject_extra_values_without_writing() {
    let own = scratch("cli-extra-values");
    std::fs::create_dir(&own).unwrap();
    let input = own.join("input.nw");
    let output = own.join("output.nw");
    let original = b"GLEVNW01\nBOARD 0 0 2 0 ABAC\n";
    std::fs::write(&input, original).unwrap();
    let input_arg = input.to_str().unwrap();
    let output_arg = output.to_str().unwrap();

    for values in [
        vec!["paint", input_arg, "0", "0", "1", "1", "7"],
        vec!["fill", input_arg, "0", "0", "7"],
    ] {
        let mut extra = values.clone();
        extra.extend(["99", "--out", output_arg]);
        let rejected = run(&extra);
        assert!(!rejected.status.success(), "{extra:?}");
        assert!(text(&rejected.stderr).contains("argument: 99"));
        assert!(!output.exists());

        let mut in_place = values.clone();
        in_place.extend(["99", "--in-place"]);
        assert!(!run(&in_place).status.success());
        assert_eq!(std::fs::read(&input).unwrap(), original);

        let mut valid = values;
        valid.extend(["--out", output_arg]);
        let written = run(&valid);
        assert!(written.status.success(), "{}", text(&written.stderr));
        assert_eq!(Document::open(&output).unwrap().tile(0, 0), Some(7));
        assert_eq!(std::fs::read(&input).unwrap(), original);
        std::fs::remove_file(&output).unwrap();
    }
    std::fs::remove_file(&input).unwrap();
    std::fs::remove_dir(&own).unwrap();
}
