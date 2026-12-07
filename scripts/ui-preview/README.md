# UI preview without Tauri

Renders the React UI in a normal browser with fake plugin data, for screenshots.

1. `npx vite --port 5173`
2. `PWREQ=$(npm root -g)/x.js node scripts/ui-preview/shoot.mjs http://localhost:5173 <out-dir>`

`mock.js` stands in for the Rust engine. It never touches a real FL Studio folder.
