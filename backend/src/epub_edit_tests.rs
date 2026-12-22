use super::*;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

pub const CH1: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>One</title><link rel="stylesheet" type="text/css" href="../css/style.css"/></head>
<body>
<section id="one" epub:type="chapter">
<h1>Chapter One</h1>
<p>She said teh words <em>very</em> quietly,
  and left.</p>
<p class="feed">&gt; SYS: unit CR-7 online</p>
<div class="feed"><p>&gt; SYS: second line</p></div>
<p>Plain &amp; simple.</p>
</section>
</body>
</html>
"#;

pub const CH2: &str = r#"<?xml version='1.0' encoding='utf-8'?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Two</title><style type="text/css">.it { font-style: italic }</style></head>
<body><div class="calibre">
<h2 class="c">Chapter Two</h2>
<p class="calibre1"><span class="it">Seven</span> looked at the <a href="ch1.xhtml#one">map</a>.&nbsp;Then waited.</p>
<p class="calibre1">An image <img src="../img/x.png" alt="star"/> here.</p>
<p class="calibre1">Line one<br/>line two</p>
</div></body></html>
"#;

const CSS: &str = r#"/* book */
@font-face { font-family: "Mono X"; src: url(a.ttf); }
body { margin: 0 }
.feed { font-family: "Courier New", monospace; color: #8a8; }
@media screen { .wide { width: 100% } }
"#;

const NAV: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>toc</title></head>
<body><nav epub:type="landmarks"><ol><li><a href="text/ch1.xhtml">Start</a></li></ol></nav>
<nav epub:type="toc"><ol>
<li><a href="text/ch1.xhtml">Chapter <em>One</em></a></li>
<li><a href="text/ch2.xhtml#top">Chapter Two</a></li>
</ol></nav></body></html>
"#;

const OPF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:test</dc:identifier><dc:title>Test</dc:title></metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
<item id="css" href="css/style.css" media-type="text/css"/>
<item id="img" href="img/x.png" media-type="image/png"/>
</manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>
"#;

const CONTAINER: &str = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

pub fn build(mime_first: bool) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let add = |w: &mut zip::ZipWriter<Cursor<Vec<u8>>>, name: &str, data: &[u8], o| {
        w.start_file(name, o).unwrap();
        w.write_all(data).unwrap();
    };
    if mime_first {
        add(&mut w, "mimetype", MIMETYPE, stored);
    }
    add(
        &mut w,
        "META-INF/container.xml",
        CONTAINER.as_bytes(),
        deflated,
    );
    add(&mut w, "OEBPS/content.opf", OPF.as_bytes(), deflated);
    add(&mut w, "OEBPS/nav.xhtml", NAV.as_bytes(), deflated);
    add(&mut w, "OEBPS/css/style.css", CSS.as_bytes(), deflated);
    add(&mut w, "OEBPS/text/ch1.xhtml", CH1.as_bytes(), deflated);
    add(&mut w, "OEBPS/text/ch2.xhtml", CH2.as_bytes(), deflated);
    let png: Vec<u8> = (0..400u32).map(|i| (i * 7 % 251) as u8).collect();
    add(&mut w, "OEBPS/img/x.png", &png, stored);
    if !mime_first {
        add(&mut w, "mimetype", MIMETYPE, deflated);
    }
    w.set_comment("made by a test");
    w.finish().unwrap().into_inner()
}

fn chapter(x: &str, css: &str) -> Chapter {
    let mut st = Styles::default();
    st.add_css(css);
    parse_chapter(x, &st).unwrap()
}

fn local_records(b: &[u8]) -> HashMap<String, Vec<u8>> {
    let l = zip_layout(b).unwrap();
    l.entries
        .iter()
        .map(|e| {
            (
                e.name.clone(),
                b[e.local_off..e.local_off + e.local_len].to_vec(),
            )
        })
        .collect()
}

#[test]
fn splice_keeps_other_entries_byte_for_byte() {
    let src = build(true);
    let mut repl = HashMap::new();
    let new_ch1 = CH1.replace("teh", "the");
    repl.insert(
        "OEBPS/text/ch1.xhtml".to_string(),
        new_ch1.clone().into_bytes(),
    );
    let out = splice_zip(&src, &repl).unwrap();

    validate(&out, &repl, 8).unwrap();
    let before = local_records(&src);
    let after = local_records(&out);
    for (name, rec) in &before {
        if name == "OEBPS/text/ch1.xhtml" {
            assert_ne!(rec, &after[name]);
        } else {
            assert_eq!(rec, &after[name], "{name} changed");
        }
    }
    let mut z = zip::ZipArchive::new(Cursor::new(&out[..])).unwrap();
    assert_eq!(z.by_index(0).unwrap().name(), "mimetype");
    assert_eq!(z.comment(), b"made by a test");
    assert_eq!(read_text(&mut z, "OEBPS/text/ch1.xhtml").unwrap(), new_ch1);
}

#[test]
fn splice_puts_mimetype_first_and_stored() {
    let src = build(false);
    let out = splice_zip(&src, &HashMap::new()).unwrap();
    validate(&out, &HashMap::new(), 8).unwrap();
    assert_eq!(&out[30..38], b"mimetype");
    assert_eq!(&out[38..58], MIMETYPE);
}

#[test]
fn empty_splice_is_identical() {
    let src = build(true);
    assert_eq!(splice_zip(&src, &HashMap::new()).unwrap(), src);
}

#[test]
fn package_reads_spine_and_toc_titles() {
    let pkg = package(&build(true)).unwrap();
    let got: Vec<_> = pkg
        .spine
        .iter()
        .map(|s| (s.href.as_str(), s.title.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("OEBPS/text/ch1.xhtml", "Chapter One"),
            ("OEBPS/text/ch2.xhtml", "Chapter Two")
        ]
    );
    assert!(!pkg.signed);
}

#[test]
fn paragraphs_italics_and_feed_lines() {
    let ch = chapter(CH1, CSS);
    let tags: Vec<_> = ch.blocks.iter().map(|b| b.tag.as_str()).collect();
    assert_eq!(tags, ["h1", "p", "p", "p", "p"]);
    let p = &ch.blocks[1];
    assert_eq!(p.kind, "rich");
    assert_eq!(plain(&p.segs), "She said teh words very quietly, and left.");
    assert!(p.segs.iter().any(|s| s.t == "very" && s.i));
    assert!(ch.blocks[2].fx.m, "class feed is monospace");
    assert!(ch.blocks[3].fx.m, "feed on the parent div counts");
    assert!(!ch.blocks[4].fx.m);
    assert_eq!(plain(&ch.blocks[2].segs), "> SYS: unit CR-7 online");
    assert_eq!(
        markdown(&p.segs),
        "She said teh words *very* quietly, and left."
    );
}

#[test]
fn unchanged_paragraph_is_not_touched() {
    let ch = chapter(CH1, CSS);
    for b in &ch.blocks {
        assert!(rewrite_block(CH1, &ch, b, &b.segs).unwrap().is_none());
    }
}

#[test]
fn rich_edit_keeps_italics() {
    let ch = chapter(CH1, CSS);
    let b = &ch.blocks[1];
    let mut segs = b.segs.clone();
    segs[0].t = segs[0].t.replace("teh", "the");
    let c = rewrite_block(CH1, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(
        c.new_xml,
        "She said the words <em>very</em> quietly, and left."
    );
    let x = apply_inners(CH1, &ch, &[(c.index, c.new_xml.clone())]).unwrap();
    check_xml(&x).unwrap();
    assert_eq!(x.replace(&c.new_xml, ""), CH1.replace(&c.old_xml, ""));
}

#[test]
fn rich_edit_can_add_italics() {
    let ch = chapter(CH1, CSS);
    let b = &ch.blocks[4];
    let segs = vec![
        Seg {
            t: "Plain & ".into(),
            ..Seg::default()
        },
        Seg {
            t: "simple".into(),
            i: true,
            ..Seg::default()
        },
        Seg {
            t: ".".into(),
            ..Seg::default()
        },
    ];
    let c = rewrite_block(CH1, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "Plain &amp; <em>simple</em>.");
    assert_eq!(markdown(&c.new_segs), "Plain & *simple*.");
}

#[test]
fn rich_edit_can_make_a_log_line() {
    let ch = chapter(CH1, CSS);
    let b = &ch.blocks[4];
    let segs = vec![Seg {
        t: "Plain & simple.".into(),
        m: true,
        ..Seg::default()
    }];
    let c = rewrite_block(CH1, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "<code>Plain &amp; simple.</code>");
    assert_eq!(markdown(&c.new_segs), "`Plain & simple.`");
    let x = apply_inners(CH1, &ch, &[(c.index, c.new_xml.clone())]).unwrap();
    check_xml(&x).unwrap();
    let again = chapter(&x, CSS);
    let nb = &again.blocks[4];
    assert_eq!(nb.kind, "rich", "a bare code span stays editable");
    assert!(nb.segs.iter().all(|s| s.m));
    assert!(rewrite_block(&x, &again, nb, &nb.segs).unwrap().is_none());
}

#[test]
fn feed_paragraph_gets_no_extra_code_tag() {
    let ch = chapter(CH1, CSS);
    let b = &ch.blocks[2];
    let mut segs = b.segs.clone();
    for s in &mut segs {
        s.m = true;
        s.t = s.t.replace("online", "offline");
    }
    let c = rewrite_block(CH1, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "&gt; SYS: unit CR-7 offline");
}

#[test]
fn markup_in_text_is_escaped() {
    let ch = chapter(CH1, CSS);
    let b = &ch.blocks[4];
    let segs = vec![Seg {
        t: "<b>x</b> & &nbsp;".into(),
        ..Seg::default()
    }];
    let c = rewrite_block(CH1, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "&lt;b&gt;x&lt;/b&gt; &amp; &amp;nbsp;");
    let x = apply_inners(CH1, &ch, &[(c.index, c.new_xml)]).unwrap();
    check_xml(&x).unwrap();
}

#[test]
fn runs_edit_keeps_spans_links_and_images() {
    let book = build(true);
    let mut zip = zip::ZipArchive::new(Cursor::new(&book[..])).unwrap();
    let st = chapter_styles(&mut zip, "OEBPS/text/ch2.xhtml", CH2);
    let ch = parse_chapter(CH2, &st).unwrap();
    let b = &ch.blocks[1];
    assert_eq!(b.kind, "runs");
    assert!(b.segs[0].i, "span.it is italic through the inline style");
    assert_eq!(plain(&b.segs), "Seven looked at the map.\u{a0}Then waited.");
    let mut segs = b.segs.clone();
    let last = segs.len() - 1;
    segs[last].t = ".\u{a0}Then waited again.".into();
    let c = rewrite_block(CH2, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(
        c.new_xml,
        "<span class=\"it\">Seven</span> looked at the <a href=\"ch1.xhtml#one\">map</a>.\u{a0}Then waited again."
    );

    let img = &ch.blocks[2];
    assert!(img.segs.iter().any(|s| s.x.as_deref() == Some("star")));
    let mut segs = img.segs.clone();
    segs[1].x = None;
    segs[1].t = "oops".into();
    assert!(rewrite_block(CH2, &ch, img, &segs).is_err());

    let br = &ch.blocks[3];
    assert_eq!(br.kind, "rich", "a class on the paragraph itself is fine");
    assert_eq!(plain(&br.segs), "Line one\nline two");
    let mut segs = br.segs.clone();
    segs[2].t = "line 2".into();
    let c = rewrite_block(CH2, &ch, br, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "Line one<br/>line 2");
}

#[test]
fn shape_change_is_rejected_for_runs() {
    let ch = chapter(CH2, "");
    let b = &ch.blocks[1];
    assert!(rewrite_block(CH2, &ch, b, &b.segs[..1]).is_err());
}

#[test]
fn xml_check_catches_breakage() {
    assert!(check_xml("<a><b></a></b>").is_err());
    assert!(check_xml("<a>&nbsp;</a>").is_err());
    assert!(
        check_xml("<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\" \"x\"><a>&nbsp;</a>")
            .is_ok()
    );
    assert!(check_xml("<a>1 & 2</a>").is_err());
    assert!(check_xml("<a x=\"1\" x=\"2\"/>").is_err());
    assert!(check_xml(CH1).is_ok());
    assert!(check_xml(CH2).is_ok());
}

#[test]
fn unknown_entity_stays_read_only() {
    let x = "<html><body><p>a &custom; b</p></body></html>";
    let ch = chapter(x, "");
    assert_eq!(ch.blocks[0].kind, "runs");
    assert!(ch.blocks[0].segs[0].ro);
}

#[test]
fn preformatted_keeps_whitespace() {
    let x = "<html><body><pre>a\n  b</pre></body></html>";
    let ch = chapter(x, "");
    let b = &ch.blocks[0];
    assert!(b.fx.pre && b.fx.m);
    assert_eq!(plain(&b.segs), "a\n  b");
    let segs = vec![Seg {
        t: "a\n  c".into(),
        ..Seg::default()
    }];
    let c = rewrite_block(x, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(c.new_xml, "a\n  c");
}

#[test]
fn join_path_resolves_relative_hrefs() {
    assert_eq!(
        join_path("OEBPS/text/", "../css/a%20b.css"),
        "OEBPS/css/a b.css"
    );
    assert_eq!(join_path("", "ch1.xhtml#x"), "ch1.xhtml");
}

fn doc_of(ch: &Chapter) -> Vec<DocItem> {
    ch.blocks
        .iter()
        .map(|b| DocItem {
            src: Some(b.i),
            tpl: None,
            segs: b.segs.clone(),
            sep: None,
        })
        .collect()
}

fn seps(ch: &Chapter) -> Vec<DocItem> {
    let mut doc = doc_of(ch);
    for (d, b) in doc.iter_mut().zip(&ch.blocks) {
        d.sep = Some(b.sep);
    }
    doc
}

fn broken(x: &str) -> Vec<bool> {
    check_xml(x).unwrap();
    chapter(x, CSS).blocks.iter().map(|b| b.sep).collect()
}

fn t(s: &str) -> Seg {
    Seg {
        t: s.into(),
        ..Seg::default()
    }
}

#[test]
fn split_paragraph_copies_its_tag() {
    let ch = chapter(CH1, CSS);
    let mut doc = doc_of(&ch);
    doc[1].segs = vec![t("She said teh words.")];
    doc.insert(
        2,
        DocItem {
            src: None,
            tpl: Some(1),
            segs: vec![
                Seg {
                    t: "Very".into(),
                    i: true,
                    ..Seg::default()
                },
                t(" quietly, and left."),
            ],
            sep: None,
        },
    );
    let (x, changes) = restructure(CH1, &ch, &doc).unwrap();
    check_xml(&x).unwrap();
    assert!(x.contains("<p>She said teh words.</p>\n<p><em>Very</em> quietly, and left.</p>"));
    assert!(x.contains("<p class=\"feed\">&gt; SYS: unit CR-7 online</p>"));
    let re = chapter(&x, CSS);
    assert_eq!(re.blocks.len(), 6);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].index, 1);
    assert_eq!(
        changes[0].new_md,
        "She said teh words.\n\n*Very* quietly, and left."
    );
}

#[test]
fn merge_removes_the_joined_paragraph() {
    let ch = chapter(CH1, CSS);
    let mut doc = doc_of(&ch);
    let mut joined = ch.blocks[1].segs.clone();
    joined.push(t(" "));
    joined.extend(ch.blocks[4].segs.clone());
    doc[1].segs = joined;
    doc.remove(4);
    let (x, changes) = restructure(CH1, &ch, &doc).unwrap();
    check_xml(&x).unwrap();
    assert!(!x.contains("<p>Plain &amp; simple.</p>"));
    assert!(x.contains("and left. Plain &amp; simple.</p>"));
    assert!(
        x.contains("</div>\n</section>"),
        "whitespace before the removed paragraph goes too"
    );
    let re = chapter(&x, CSS);
    assert_eq!(re.blocks.len(), 4);
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[1].index, 4);
    assert_eq!(changes[1].new_md, "");
}

#[test]
fn unchanged_doc_changes_nothing() {
    let ch = chapter(CH1, CSS);
    let (x, changes) = restructure(CH1, &ch, &doc_of(&ch)).unwrap();
    assert_eq!(x, CH1);
    assert!(changes.is_empty());
}

#[test]
fn scene_break_goes_in_and_comes_out_again() {
    let ch = chapter(CH1, CSS);
    let mut doc = seps(&ch);
    doc[4].sep = Some(true);
    let (x, changes) = restructure(CH1, &ch, &doc).unwrap();
    assert!(x.contains("</div>\n<hr/>\n<p>Plain &amp; simple.</p>"));
    assert_eq!(broken(&x), [false, false, false, false, true]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].index, 4);
    assert_eq!(changes[0].old_md, "Plain & simple.");
    assert_eq!(changes[0].new_md, "* * *\n\nPlain & simple.");

    let ch = chapter(&x, CSS);
    let (same, none) = restructure(&x, &ch, &seps(&ch)).unwrap();
    assert_eq!(same, x);
    assert!(none.is_empty());

    let mut doc = seps(&ch);
    doc[4].sep = Some(false);
    let (back, changes) = restructure(&x, &ch, &doc).unwrap();
    assert_eq!(back, CH1);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].old_md, "* * *\n\nPlain & simple.");
    assert_eq!(changes[0].new_md, "Plain & simple.");
    assert_ne!(changes[0].old_xml, changes[0].new_xml);
}

#[test]
fn scene_break_in_the_middle_of_a_paragraph() {
    let ch = chapter(CH1, CSS);
    let mut doc = seps(&ch);
    doc[4].segs = vec![t("Plain &")];
    doc.push(DocItem {
        src: None,
        tpl: Some(4),
        segs: vec![t("simple.")],
        sep: Some(true),
    });
    let (x, changes) = restructure(CH1, &ch, &doc).unwrap();
    assert!(x.contains("<p>Plain &amp;</p>\n<hr/>\n<p>simple.</p>"));
    assert_eq!(changes[0].new_md, "Plain &\n\n* * *\n\nsimple.");

    // undone after it was saved: the second half and its break both go
    let ch = chapter(&x, CSS);
    let mut doc = seps(&ch);
    doc[4].segs = vec![t("Plain & simple.")];
    doc.pop();
    let (back, _) = restructure(&x, &ch, &doc).unwrap();
    assert_eq!(back, CH1);
}

#[test]
fn cut_after_a_space_does_not_pile_up_spaces() {
    for (css, tail) in [("", ""), (".feed { white-space: pre-wrap }", " ")] {
        let ch = chapter(CH1, css);
        let mut doc = seps(&ch);
        doc[2].segs = vec![t("> SYS: ")];
        doc.insert(
            3,
            DocItem {
                src: None,
                tpl: Some(2),
                segs: vec![t("unit CR-7 online")],
                sep: Some(true),
            },
        );
        let (x, _) = restructure(CH1, &ch, &doc).unwrap();
        assert!(x.contains(&format!("&gt; SYS:{tail}</p>\n<hr/>")), "{x}");

        let ch = chapter(&x, css);
        let mut doc = seps(&ch);
        doc[2].segs = vec![t("> SYS: unit CR-7 online")];
        doc.remove(3);
        assert_eq!(restructure(&x, &ch, &doc).unwrap().0, CH1);
    }
}

#[test]
fn new_scene_break_looks_like_the_others() {
    let x = CH1.replace(
        "<p class=\"feed\">",
        "<hr class=\"stars\" id=\"b1\"></hr>\n<p class=\"feed\">",
    );
    let ch = chapter(&x, CSS);
    assert_eq!(broken(&x), [false, false, true, false, false]);
    let mut doc = seps(&ch);
    doc[4].sep = Some(true);
    let (added, _) = restructure(&x, &ch, &doc).unwrap();
    assert!(added.contains("<hr class=\"stars\"/>\n<p>Plain"));
    assert!(added.contains("<hr class=\"stars\" id=\"b1\"></hr>\n<p class=\"feed\">"));

    doc[2].sep = Some(false);
    doc[4].sep = Some(false);
    assert_eq!(restructure(&x, &ch, &doc).unwrap().0, CH1);
}

#[test]
fn removed_paragraph_never_leaves_two_breaks() {
    let x = CH1
        .replace("<p>She", "<hr/>\n<p>She")
        .replace("<p class=\"feed\">", "<hr/>\n<p class=\"feed\">")
        .replace("<p>Plain", "<hr/>\n<p>Plain");
    let ch = chapter(&x, CSS);
    let mut doc = seps(&ch);
    doc.remove(1);
    let (y, _) = restructure(&x, &ch, &doc).unwrap();
    assert_eq!(y.matches("<hr/>").count(), 2);
    assert_eq!(broken(&y), [false, true, false, true]);

    let mut doc = seps(&ch);
    doc.pop();
    let (y, _) = restructure(&x, &ch, &doc).unwrap();
    assert_eq!(y.matches("<hr/>").count(), 2, "no break left at the end");

    // an editor page from before breaks could be edited sends no sep
    let mut doc = doc_of(&ch);
    doc.pop();
    let (y, _) = restructure(&x, &ch, &doc).unwrap();
    assert_eq!(y.matches("<hr/>").count(), 3);
}

#[test]
fn no_scene_break_between_list_items() {
    let x = CH1.replace(
        "<p>Plain &amp; simple.</p>",
        "<ul><li>one</li><li>two</li></ul>",
    );
    let ch = chapter(&x, CSS);
    let mut doc = seps(&ch);
    doc[5].sep = Some(true);
    assert!(restructure(&x, &ch, &doc).is_err());
}

#[test]
fn line_break_inside_a_paragraph() {
    let ch = chapter(CH1, CSS);
    let mut segs = vec![t("Plain &")];
    segs.push(Seg {
        br: true,
        ..Seg::default()
    });
    segs.push(t("simple."));
    let c = rewrite_block(CH1, &ch, &ch.blocks[4], &segs)
        .unwrap()
        .unwrap();
    assert_eq!(c.new_xml, "Plain &amp;<br/>simple.");
}

#[test]
fn structure_edits_refuse_to_drop_markup() {
    let ch = chapter(CH2, "");
    let mut doc = doc_of(&ch);
    doc.remove(1);
    assert!(
        restructure(CH2, &ch, &doc).is_err(),
        "span and link would be lost"
    );

    let mut doc = doc_of(&ch);
    doc.insert(
        2,
        DocItem {
            src: None,
            tpl: Some(1),
            segs: vec![t("x")],
            sep: None,
        },
    );
    assert!(
        restructure(CH2, &ch, &doc).is_err(),
        "template has fixed markup"
    );

    let mut doc = doc_of(&ch);
    doc.swap(1, 2);
    assert!(restructure(CH2, &ch, &doc).is_err(), "no reordering");
}

const LEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml">
<head><title>Lead</title></head>
<body>
<h1>Chapter One</h1>
<p><span class="lead">CR-7 had done the</span> hand in two hours.</p>
<p>Next <span class="x" id="n1">note</span> here.</p>
</body>
</html>
"#;

#[test]
fn lead_in_span_leaves_the_paragraph_editable() {
    let ch = chapter(LEAD, ".lead{font-weight:bold;text-transform:uppercase}");
    let b = &ch.blocks[1];
    assert_eq!(b.kind, "rich");
    assert!(
        b.segs.iter().all(|s| !s.b),
        "the lead-in's look is decoration, not bold text"
    );
    assert_eq!(plain(&b.segs), "CR-7 had done the hand in two hours.");
    assert!(
        rewrite_block(LEAD, &ch, b, &b.segs).unwrap().is_none(),
        "an untouched paragraph keeps its lead-in"
    );
    let segs = vec![
        Seg {
            t: "CR-7 had done the hand in ".into(),
            ..Seg::default()
        },
        Seg {
            t: "two".into(),
            b: true,
            ..Seg::default()
        },
        Seg {
            t: " hours. More text.".into(),
            ..Seg::default()
        },
    ];
    let c = rewrite_block(LEAD, &ch, b, &segs).unwrap().unwrap();
    assert_eq!(
        c.new_xml,
        "CR-7 had done the hand in <strong>two</strong> hours. More text."
    );
    let x = apply_inners(LEAD, &ch, &[(c.index, c.new_xml.clone())]).unwrap();
    check_xml(&x).unwrap();
    assert_eq!(
        ch.blocks[2].kind, "runs",
        "a span with an id further in still locks"
    );
}
