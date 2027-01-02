/**
 * The Mac App Store build (apple/scripts/build-app.sh sets VITE_STORE). It may
 * not update itself, ask for an administrator password or download engines.
 */
export const IS_STORE = import.meta.env.VITE_STORE === "1";
