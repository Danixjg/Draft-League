// Stands in for `@tauri-apps/api/event` in the web version. The desktop app sends events
// when something finishes loading in the background; here everything is loaded before the
// first answer, so there are none.
const none = async () => {}

export const listen = async () => () => {}
export const once = listen
export const emit = none
export const emitTo = none
