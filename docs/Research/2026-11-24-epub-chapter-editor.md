# EPUB chapter editor: container rules, zip repack, prose editing UX

Date: 2026-11-24. Used for the book editor (`backend/src/book_edit.rs`, `frontend/src/routes/edit-book/[ol_key]`).

## 1. EPUB container and XHTML

Findings (EPUB 3.3):
- Zip entries must be Stored or Deflate. No zip-level encryption. ZIP64 only when needed (§4.3.2).
- `mimetype` must be the first entry, content exactly `application/epub+zip` (no BOM, no newline), Stored, and its local header must have no extra field (§4.3.3). Bytes: extra length 0 at offset 28, name at 30..38, content at 38..58.
- epubcheck codes a bad repack hits: PKG_005 (extra field on mimetype), PKG_006 (mimetype not first), PKG_007 (content), OPF_060 (duplicate entry), RSC_005/RSC_016 (parse errors), HTM_011 (undeclared entity).
- Files listed in `META-INF/encryption.xml` are ciphertext. Font obfuscation keys off `dc:identifier`, so never touch the OPF identifier. Changing a file signed in `signatures.xml` breaks the signature.
- Content documents must be well-formed XML (§6.1.2). Under `<!DOCTYPE html>` only `&amp; &lt; &gt; &quot; &apos;` exist; `&nbsp;` is an error. EPUB 2 files that reference the XHTML 1.1 DTD get the HTML entity set from browsers.
- epubjs parses chapters with `DOMParser(..., "application/xhtml+xml")`. DOMParser does not throw on bad XML, it returns a document with `<parsererror>`, so a broken chapter shows as an error or a cut-off chapter.

Rules for our use:
- Write `mimetype` fresh as the first entry, Stored, no extra field. Assert the bytes in a test.
- Refuse to edit when `encryption.xml` lists the chapter, or when `signatures.xml` exists.
- Check the new chapter is well-formed before writing. Never introduce named entities: write literal UTF-8 or `&amp; &lt; &gt;`. Keep the XML declaration and DOCTYPE as they are.

## 2. zip crate 2.6.1

Findings:
- `raw_copy_file` copies compressed bytes without recompressing; CRC and sizes come from the source unchecked. It keeps compression method, mtime, unix mode, name bytes and the UTF-8 flag. It rebuilds the local header, so per-entry extra fields and per-file comments are dropped.
- New entries get no extra field unless large_file, alignment or AES is set, so `SimpleFileOptions::default().compression_method(Stored)` gives a valid mimetype entry.
- The archive comment is not carried over; copy it with `set_raw_comment`.
- Call `finish()` explicitly; finishing on drop can fail silently.

Rules for our use:
- Read entries with `by_index_raw` in order, write mimetype first, raw-copy the rest, write the edited chapter Deflated in its original position.
- Write to a temp file next to the book, finish, fsync, reopen and check every entry, then rename over the original. Keep the old file as the revision snapshot.
- "Byte for byte" means the entry data. Zip headers are rebuilt by the writer.

## 3. Prose editing UX

Findings:
- Ghost autosaves when typing stops or every 60 s and keeps a local copy. Notion records a version every 10 min of active editing. Google Docs groups edits into sessions and restores with a confirm.
- Comfortable measure is 45 to 75 characters (66 ideal); WCAG 1.4.8 asks for 80 or fewer and line height 1.5.
- On Android Chrome 108+ the keyboard resizes only the visual viewport. Touch targets: 24 px minimum (WCAG 2.5.8), 44 px preferred.

Rules for our use:
- Save 1 to 2 s after typing stops. Show `saving`, `saved`, `not saved, retry`, `offline`. Quiet text, no toasts. Warn on leaving with unsaved changes.
- Group saves by the same person in the same chapter within 10 minutes into one revision.
- Restoring creates a new revision and asks first.
- History shows only changed paragraphs with inline ins/del that use strike and underline as well as colour.
- Column `max-width: ~65ch`, line height around 1.6. Buttons 44 px on touch.

## 4. contenteditable

Findings:
- `beforeinput` can cancel `insertParagraph`, `insertLineBreak`, `insertFromPaste`, `historyUndo`, `historyRedo`, but not IME composition. It may not fire for autocorrect or IME, so handle `input` as well.
- Android Gboard sends keyCode 229 and odd composition sequences.
- Native undo breaks once a script changes the DOM.

Rules for our use:
- One contenteditable per paragraph. Block Enter (beforeinput and keydown fallback). Paste as plain text with newlines turned into spaces.
- Never touch the DOM during composition. Read the paragraph back on `input`.
- Keep our own undo stack, since undo has to cross paragraphs and survive saves; intercept `historyUndo`/`historyRedo` and Ctrl+Z.
- Restore the caret as (paragraph, text offset) via a TreeWalker over text nodes.

## 5. Word diff

- Paragraphs are aligned by index (no adding or removing), so only changed paragraphs are diffed.
- Tokenise into words, spaces and punctuation; an LCS table over a few hundred tokens is cheap and needs no dependency. Merge runs of the same kind; fold a one-token unchanged run between two changes into the change.

## Sources

- EPUB 3.3: https://www.w3.org/TR/epub-33/
- EPUB 2.0.1 OPS: https://idpf.org/epub/20/spec/OPS_2.0.1_draft.htm
- WHATWG XHTML parsing: https://html.spec.whatwg.org/multipage/xhtml.html
- EPUBCheck messages: https://w3c.github.io/epubcheck/docs/messages/
- epubjs request: https://github.com/futurepress/epub.js/blob/master/src/utils/request.js
- MDN DOMParser: https://developer.mozilla.org/en-US/docs/Web/API/DOMParser/parseFromString
- zip 2.6.1: https://docs.rs/zip/2/zip/write/struct.ZipWriter.html, https://docs.rs/zip/2.6.1/src/zip/write.rs.html
- Ghost: https://ghost.org/changelog/auto-save/, https://ghost.org/changelog/post-history/
- Notion: https://www.notion.com/help/duplicate-delete-and-restore-content
- Google Docs: https://support.google.com/docs/answer/190843
- WCAG 1.4.8: https://www.w3.org/WAI/WCAG22/Understanding/visual-presentation
- WCAG 2.5.8: https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum
- Chrome viewport: https://developer.chrome.com/blog/viewport-resize-behavior
- Input Events L2: https://w3c.github.io/input-events/
- MDN beforeinput: https://developer.mozilla.org/en-US/docs/Web/API/Element/beforeinput_event
- jsdiff: https://github.com/kpdecker/jsdiff
