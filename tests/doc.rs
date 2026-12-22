use epub::doc::EpubDoc;
use epub::doc::EpubVersion;
use epub::doc::MetadataItem;
use std::io::{Cursor, Write};
use std::path::Path;

#[test]
#[cfg(feature = "mock")]
fn doc_mock() {
    let doc = EpubDoc::mock();
    assert!(doc.is_ok());
}

#[test]
fn doc_open() {
    let doc = EpubDoc::new("test.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();
    let doc2 = EpubDoc::new("tests/docs/Metamorphosis-jackson.epub").unwrap();
    assert_eq!(Path::new("OEBPS"), doc.root_base);
    assert_eq!(Path::new("OEBPS/content.opf"), doc.root_file);

    assert_eq!(23, doc.resources.len());
    {
        let tpage = doc.resources.get("titlepage.xhtml");
        assert_eq!(tpage.unwrap().path, Path::new("OEBPS/Text/titlepage.xhtml"));
    }

    {
        assert_eq!(17, doc.spine.len());
        assert_eq!("titlepage.xhtml", doc.spine[0].idref);
    }

    {
        let unique_identifier = doc.unique_identifier.clone();
        assert_eq!(
            unique_identifier.unwrap(),
            "urn:uuid:09132750-3601-4d19-b3a4-55fdf8639849"
        );
    }

    {
        let identifier = doc.mdata("identifier").unwrap();
        let scheme = identifier.refinement("scheme").unwrap();
        assert_eq!(scheme.value, "UUID");
    }

    {
        let title = doc.get_title().unwrap_or_default();
        assert_eq!(title, "Todo es mío");
    }

    {
        let creator = doc.mdata("creator").unwrap();
        assert_eq!(creator.value, "Daniel Garcia");
        let role = creator.refinement("role").unwrap();
        assert_eq!(role.value, "aut");
    }

    {
        let cover = doc.get_cover_id();
        assert_eq!(cover, Some("portada.png".into()));
    }

    {
        let modified = doc.mdata("dcterms:modified");
        assert_eq!(modified.unwrap().value, "2015-08-10T18:12:03Z");
    }

    {
        let release_identifier = doc.get_release_identifier();
        assert_eq!(
            release_identifier.unwrap(),
            "urn:uuid:09132750-3601-4d19-b3a4-55fdf8639849@2015-08-10T18:12:03Z"
        );
    }

    {
        let unique_identifier = doc2.unique_identifier.clone();
        assert_eq!(
            "http://metamorphosiskafka.pressbooks.com",
            unique_identifier.unwrap()
        );
    }

    {
        let release_identifier = doc2.get_release_identifier();
        assert_eq!(None, release_identifier);
    }
}

#[test]
fn doc_open_epub3() {
    let doc = EpubDoc::new("tests/docs/fatbf.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();

    {
        // Test refinements
        let mut iter = doc.metadata.iter();
        let finder = |item: &&MetadataItem| item.property == "identifier";

        let identifier = iter.find(finder).unwrap();
        assert!(identifier.refined.is_empty());

        let identifier = iter.find(finder).unwrap();
        let ident_type = identifier.refinement("identifier-type").unwrap();
        assert_eq!(ident_type.scheme, Some("onix:codelist5".to_string()));
        assert_eq!(ident_type.value, "15");
    }

    {
        // Test cover
        let cover_mime = doc.get_cover_id().and_then(|id| doc.get_resource_mime(&id));
        assert_eq!(cover_mime, Some("image/jpeg".to_string()));
    }

    {
        // Test nav
        let nav_mime = doc.get_nav_id().and_then(|id| doc.get_resource_mime(&id));
        assert_eq!(nav_mime, Some("application/xhtml+xml".to_string()));
    }
}

#[test]
fn toc_test() {
    let doc = EpubDoc::new("test.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();

    assert!(!doc.toc.is_empty());
    for nav in doc.toc.iter() {
        let chapter = doc.resource_uri_to_chapter(&nav.content);
        assert!(chapter.is_some());
        assert_eq!(nav.play_order.unwrap(), chapter.unwrap());
    }
}

#[test]
fn toc_title_test() {
    let doc = EpubDoc::new("test.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();

    assert!(doc.toc_title == "Todo es mío");
}

#[test]
fn test_toc_play_order() {
    let doc = EpubDoc::new("test.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();

    assert!(!doc.toc.is_empty());
    let mut previous_order = None;
    for nav in doc.toc.iter() {
        nav.play_order.map(|order| {
            if let Some(prev) = previous_order {
                assert!(prev < order, "Play order is not increasing");
            }
            previous_order = Some(order);
        });
    }
}

#[test]
fn version_test() {
    let doc = EpubDoc::new("test.epub");
    assert!(doc.is_ok());
    let doc = doc.unwrap();

    assert!(doc.version == EpubVersion::Version2_0);
    assert!(doc.version < EpubVersion::Version3_0);
}

/// Builds a book with a single chapter in `OEBPS/Text/c1.xhtml`
fn one_chapter_book(
    (opf, chapter_href, ncx_href): (&str, &str, &str),
    (ncx, chapter_src): (&str, &str),
) -> EpubDoc<Cursor<Vec<u8>>> {
    let container = format!(
        r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>
            <rootfile full-path="{opf}" media-type="application/oebps-package+xml"/>
        </rootfiles></container>"#
    );
    let package = format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
            <metadata/>
            <manifest>
                <item id="c1" href="{chapter_href}" media-type="application/xhtml+xml"/>
                <item id="ncx" href="{ncx_href}" media-type="application/x-dtbncx+xml"/>
            </manifest>
            <spine toc="ncx"><itemref idref="c1"/></spine>
        </package>"#
    );
    let toc = format!(
        r#"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint id="n1">
            <navLabel><text>One</text></navLabel><content src="{chapter_src}"/>
        </navPoint></navMap></ncx>"#
    );

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        ("META-INF/container.xml", container.as_str()),
        (opf, package.as_str()),
        (ncx, toc.as_str()),
        ("OEBPS/Text/c1.xhtml", "<html/>"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    EpubDoc::from_reader(zip.finish().unwrap()).unwrap()
}

fn assert_chapter_found(mut doc: EpubDoc<Cursor<Vec<u8>>>) {
    // Compared as strings, a Path would hide wrong separators on Windows
    let path = doc.resources["c1"].path.clone();
    assert_eq!(path.to_str(), Some("OEBPS/Text/c1.xhtml"));
    assert!(doc.get_resource("c1").is_some());

    assert_eq!(doc.toc.len(), 1);
    let content = doc.toc[0].content.clone();
    assert_eq!(content.to_str(), Some("OEBPS/Text/c1.xhtml"));
    assert_eq!(doc.resource_uri_to_chapter(&content), Some(0));
    assert!(doc.get_resource_by_path(&content).is_some());
}

#[test]
fn parent_dir_in_manifest() {
    assert_chapter_found(one_chapter_book(
        ("OEBPS/pkg/content.opf", "../Text/c1.xhtml", "../toc.ncx"),
        ("OEBPS/toc.ncx", "./Text/c1.xhtml"),
    ));
}

#[test]
fn parent_dir_in_toc() {
    assert_chapter_found(one_chapter_book(
        ("OEBPS/content.opf", "Text/c1.xhtml", "nav/toc.ncx"),
        ("OEBPS/nav/toc.ncx", "../Text/c1.xhtml"),
    ));
}

#[test]
fn parent_dir_above_root() {
    // The extra `..` stay at the root of the archive
    assert_chapter_found(one_chapter_book(
        (
            "OEBPS/content.opf",
            "../../../OEBPS/Text/c1.xhtml",
            "toc.ncx",
        ),
        ("OEBPS/toc.ncx", "../../../OEBPS/Text/c1.xhtml"),
    ));

    // and a file that isn't there is just not found
    let mut doc = one_chapter_book(
        ("OEBPS/content.opf", "../../../nope.xhtml", "toc.ncx"),
        ("OEBPS/toc.ncx", "../.."),
    );
    assert_eq!(doc.resources["c1"].path.to_str(), Some("nope.xhtml"));
    assert!(doc.get_resource("c1").is_none());
    assert_eq!(doc.toc[0].content.to_str(), Some(""));
    assert_eq!(doc.resource_uri_to_chapter(&doc.toc[0].content), None);
}
