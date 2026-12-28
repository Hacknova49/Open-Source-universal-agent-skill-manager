# Logo versions

The app uses `7-s-leaf-ui.svg` (copied to `public/logo.svg`). It is number 6 in the app's own blue. The others are kept for later and are not part of the build.

To switch, copy a version to `public/logo.svg`, then run `npx tauri icon public/logo.svg` to regenerate `src-tauri/icons`. That command also creates `android`, `ios`, `64x64.png` and the Windows Store logos (`Square*Logo.png`, `StoreLogo.png`), which this project does not use.

The shapes were drawn for this project. Numbers 1 to 7 are in the style of https://www.shapes.gallery/.
