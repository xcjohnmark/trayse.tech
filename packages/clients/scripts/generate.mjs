// Generates the Kit clients from the committed Anchor IDLs:
//   idls/trayse_resolution.json -> src/generated/resolution
//   idls/trayse_markets.json    -> src/generated/markets
// Run after any IDL change (`npm run generate`); the output is committed.
import { readFileSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createFromRoot, updateInstructionsVisitor } from 'codama';
import { rootNodeFromAnchor } from '@codama/nodes-from-anchor';
import { renderVisitor } from '@codama/renderers-js';

const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, '..');
const idls = join(pkg, '..', '..', 'idls');

for (const [idl, out] of [
  ['trayse_resolution.json', 'resolution'],
  ['trayse_markets.json', 'markets'],
]) {
  const anchorIdl = JSON.parse(readFileSync(join(idls, idl), 'utf8'));
  const codama = createFromRoot(rootNodeFromAnchor(anchorIdl));
  if (out === 'markets') {
    // Optional accounts whose IDL carries PDA seeds would otherwise be filled
    // with their derived address even when the account does not exist (no
    // approval, no membership, no channel, an unfunded market's vault), and
    // the program would then fail to load them. Pass them explicitly.
    codama.update(
      updateInstructionsVisitor({
        buy: { accounts: { marketAccess: { defaultValue: null }, channelMember: { defaultValue: null } } },
        cancelMarket: { accounts: { vault: { defaultValue: null } } },
        createMarket: { accounts: { channel: { defaultValue: null } } },
      }),
    );
  }
  if (out === 'resolution') {
    // The `dispute` instruction and the `Dispute` account would both export
    // DISPUTE_DISCRIMINATOR. Rename the TypeScript instruction only; its
    // on-chain discriminator comes from the IDL and does not change.
    codama.update(updateInstructionsVisitor({ dispute: { name: 'fileDispute' } }));
  }
  // Render into this package: src/generated/<name>. `syncPackageJson` is off
  // so the renderer never rewrites package.json; its runtime dependencies
  // (@solana/kit, @solana/program-client-core) are declared there by hand.
  rmSync(join(pkg, 'src', 'generated', out), { recursive: true, force: true });
  await codama.accept(
    renderVisitor(pkg, {
      generatedFolder: `src/generated/${out}`,
      formatCode: true,
      deleteFolderBeforeRendering: true,
      syncPackageJson: false,
    }),
  );
  console.log(`generated ${out} from ${idl}`);
}
