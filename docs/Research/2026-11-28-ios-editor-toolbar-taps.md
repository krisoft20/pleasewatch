# iOS Safari: toolbar buttons for a contenteditable editor

2026-11-28. A phone user on an iPhone could not use the editor's Bold, Italic and Log-line buttons.

## Findings

- On iOS, calling `preventDefault()` in a `pointerdown` handler has suppressed the `click` that should follow ([WebKit bug 195839](https://bugs.webkit.org/show_bug.cgi?id=195839), patch reviewed in 2019 per [webkit-reviews](https://lists.webkit.org/pipermail/webkit-reviews/2019-April/581998.html)). A later report says preventing pointer events on iOS still misbehaves ([bug 313688](https://bugs.webkit.org/show_bug.cgi?id=313688)); status unclear.
- Compatibility mouse events after a prevented `pointerdown` are a separate path on iOS ([bug 198124](https://bugs.webkit.org/show_bug.cgi?id=198124)).
- Tapping a toolbar can blur a contenteditable on iOS even with `preventDefault` on `mousedown` and `touchstart`, while an `<input>` keeps focus ([Ionic forum](https://forum.ionicframework.com/t/in-ionic-5-capacitor-event-preventdefault-doesnt-prevent-blur-on-div-contenteditable-true-on-ios-device/192014)).
- WebKit added tests that `preventDefault` on `mousedown` keeps an existing selection on iOS ([r247100](https://trac.webkit.org/r247100)), but `preventDefault()` does not reliably block selection changes there ([bug 249223](https://bugs.webkit.org/show_bug.cgi?id=249223)).

## Rules for our editor

- Buttons that act on the text must not depend on the live selection still being there when the tap lands. Remember the last caret or selection inside a paragraph (`lastSel`) and act on that.
- Do not gate the buttons on a non-empty selection: on a phone people tap a word, then the button. With only a caret, Bold and Italic take the word under it, and the log-line font takes the whole paragraph.
- Handle the tap on `touchend` with `preventDefault()` and run the action there; keep `onclick` for mouse and keyboard. No `preventDefault` on `pointerdown`.
- Verified locally only with emulated touch events (Chromium); the real check is an iPhone.
