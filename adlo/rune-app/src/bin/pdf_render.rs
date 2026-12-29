//! PDF page rasterization helper for Adlo Rune (Windows only).
//!
//! Reads PDF bytes from stdin and writes the rendered page image to stdout.
//! Usage: `adlo-pdf-render <page-index> [width] < document.pdf > page.bin`
//!
//! Uses the OS `Windows.Data.Pdf` renderer so the Rune shell needs no
//! third-party PDF engine (and stays free of `unsafe` in its library crate).

fn main() {
    #[cfg(windows)]
    windows_main();
    #[cfg(not(windows))]
    {
        eprintln!("adlo-pdf-render: only supported on Windows");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn windows_main() {
    use std::io::{Read, Write};
    use std::time::{SystemTime, UNIX_EPOCH};

    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
    use windows::core::HSTRING;

    let args: Vec<String> = std::env::args().collect();
    let page_index: u32 = args.get(1).and_then(|value| value.parse().ok()).unwrap_or(0);
    let width: u32 =
        args.get(2).and_then(|value| value.parse().ok()).unwrap_or(1200).clamp(64, 4096);
    let mut pdf = Vec::new();
    if let Err(error) = std::io::stdin().read_to_end(&mut pdf) {
        eprintln!("read stdin: {error}");
        std::process::exit(1);
    }
    if pdf.is_empty() {
        eprintln!("empty PDF input");
        std::process::exit(1);
    }
    // SAFETY: helper process owns this thread; WinRT requires an initialized apartment.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let unique = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let temp_path =
        std::env::temp_dir().join(format!("adlo-pdf-{}-{unique}.pdf", std::process::id()));
    if let Err(error) = std::fs::write(&temp_path, &pdf) {
        eprintln!("write temp pdf: {error}");
        std::process::exit(1);
    }
    let rendered = (|| -> Result<Vec<u8>, String> {
        let path = HSTRING::from(temp_path.to_string_lossy().as_ref());
        let file = StorageFile::GetFileFromPathAsync(&path)
            .map_err(|e| format!("GetFileFromPathAsync: {e}"))?
            .get()
            .map_err(|e| format!("GetFileFromPathAsync get: {e}"))?;
        let document = PdfDocument::LoadFromFileAsync(&file)
            .map_err(|e| format!("LoadFromFileAsync: {e}"))?
            .get()
            .map_err(|e| format!("LoadFromFileAsync get: {e}"))?;
        let page_count = document.PageCount().map_err(|e| format!("PageCount: {e}"))?;
        if page_index >= page_count {
            return Err(format!("page index {page_index} out of range (count {page_count})"));
        }
        let page = document.GetPage(page_index).map_err(|e| format!("GetPage: {e}"))?;
        let options = PdfPageRenderOptions::new().map_err(|e| format!("RenderOptions: {e}"))?;
        options.SetDestinationWidth(width).map_err(|e| format!("SetDestinationWidth: {e}"))?;
        let stream = InMemoryRandomAccessStream::new().map_err(|e| format!("Stream: {e}"))?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)
            .map_err(|e| format!("RenderWithOptionsToStreamAsync: {e}"))?
            .get()
            .map_err(|e| format!("Render get: {e}"))?;
        let size = stream.Size().map_err(|e| format!("Size: {e}"))?;
        if size == 0 {
            return Err("renderer produced empty stream".to_string());
        }
        let size_u32 = u32::try_from(size).map_err(|_| "rendered stream too large".to_string())?;
        stream.Seek(0).map_err(|e| format!("Seek: {e}"))?;
        let reader =
            DataReader::CreateDataReader(&stream).map_err(|e| format!("CreateDataReader: {e}"))?;
        reader
            .LoadAsync(size_u32)
            .map_err(|e| format!("LoadAsync: {e}"))?
            .get()
            .map_err(|e| format!("LoadAsync get: {e}"))?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).map_err(|e| format!("ReadBytes: {e}"))?;
        let _ = page.Close();
        Ok(bytes)
    })();
    let _ = std::fs::remove_file(&temp_path);
    match rendered {
        Ok(bytes) => {
            if let Err(error) = std::io::stdout().write_all(&bytes) {
                eprintln!("write stdout: {error}");
                std::process::exit(1);
            }
        },
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        },
    }
}
