// Trayse program clients (Codama, @solana/kit 8). Both programs define
// instructions with the same names (`initialize`, `setConfig`, ...), so each is
// exported as a namespace; import a single program from
// `@trayse/clients/resolution` or `@trayse/clients/markets` to use names directly.
export * as resolution from './generated/resolution';
export * as markets from './generated/markets';
export * as pdas from './pdas';
