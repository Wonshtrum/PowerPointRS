use std::io::{self, Write};

use zip::result::ZipError;
use zip::write::FileOptions;
use zip::ZipWriter;

use crate::{boilerplate as bp, Slide};

pub struct Deck {
    pub slides: Vec<Slide>,
    pub width: f32,
    pub height: f32,
}

impl From<Slide> for Deck {
    fn from(slide: Slide) -> Deck {
        Deck {
            width: slide.width,
            height: slide.height,
            slides: vec![slide],
        }
    }
}

impl Deck {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            slides: Vec::new(),
            width,
            height,
        }
    }

    pub fn new_slide(&mut self) -> &mut Slide {
        let slide = Slide::new(self.width, self.height);
        self.slides.push(slide);
        self.slides.last_mut().unwrap()
    }

    pub fn add_slide(&mut self, slide: Slide) -> usize {
        self.slides.push(slide);
        self.slides.len()
    }

    pub fn to_pptx_bytes(&self) -> Result<Vec<u8>, ZipError> {
        let mut buf = Vec::new();
        let cursor = io::Cursor::new(&mut buf);
        let mut zip = ZipWriter::new(cursor);
        self.write_parts(&mut zip)?;
        zip.finish()?;
        Ok(buf)
    }

    pub fn save<P: AsRef<std::path::Path>>(&self, path: P) -> io::Result<()> {
        let file = std::fs::File::create(path)?;
        let mut zip = ZipWriter::new(file);
        self.write_parts(&mut zip).map_err(io::Error::other)?;
        zip.finish()?;
        Ok(())
    }

    fn write_parts<W: Write + io::Seek>(&self, zip: &mut ZipWriter<W>) -> Result<(), ZipError> {
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let n = self.slides.len();

        write_file(zip, options, "[Content_Types].xml", &bp::content_types(n))?;
        write_file(zip, options, "_rels/.rels", bp::ROOT_RELS)?;

        write_file(zip, options, "docProps/core.xml", bp::DOC_PROPS_CORE)?;
        write_file(zip, options, "docProps/app.xml", &bp::doc_props_app(n))?;

        write_file(
            zip,
            options,
            "ppt/presentation.xml",
            &bp::presentation_xml(n, self.width, self.height),
        )?;
        write_file(
            zip,
            options,
            "ppt/_rels/presentation.xml.rels",
            &bp::presentation_rels(n),
        )?;
        write_file(zip, options, "ppt/presProps.xml", bp::PRES_PROPS)?;
        write_file(zip, options, "ppt/viewProps.xml", bp::VIEW_PROPS)?;
        write_file(zip, options, "ppt/tableStyles.xml", bp::TABLE_STYLES)?;

        write_file(zip, options, "ppt/theme/theme1.xml", bp::THEME1)?;

        write_file(
            zip,
            options,
            "ppt/slideMasters/slideMaster1.xml",
            bp::SLIDE_MASTER1,
        )?;
        write_file(
            zip,
            options,
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            bp::SLIDE_MASTER1_RELS,
        )?;

        write_file(
            zip,
            options,
            "ppt/slideLayouts/slideLayout1.xml",
            bp::SLIDE_LAYOUT1,
        )?;
        write_file(
            zip,
            options,
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            bp::SLIDE_LAYOUT1_RELS,
        )?;

        for (i, slide) in self.slides.iter().enumerate() {
            let idx = i + 1;
            write_file(
                zip,
                options,
                &format!("ppt/slides/slide{idx}.xml"),
                &slide.to_slide_xml(),
            )?;
            write_file(
                zip,
                options,
                &format!("ppt/slides/_rels/slide{idx}.xml.rels"),
                bp::SLIDE_RELS,
            )?;
        }

        Ok(())
    }
}

fn write_file<W: Write + io::Seek>(
    zip: &mut ZipWriter<W>,
    options: FileOptions<()>,
    name: &str,
    content: &str,
) -> Result<(), ZipError> {
    zip.start_file(name, options)?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}
