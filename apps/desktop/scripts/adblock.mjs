// Prepara la extensión que bloquea anuncios con las listas de AdGuard: la base, que incluye
// EasyList, y la de español y portugués.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const PACKAGE = "../node_modules/@adguard/dnr-rulesets/";
const OUT = "../src-tauri/adblock/";
const LISTS = [2, 9];

mkdirSync(at(OUT), { recursive: true });
const { version } = JSON.parse(readFileSync(at(`${PACKAGE}package.json`)));
for (const id of LISTS) {
  const rules = JSON.parse(readFileSync(at(`${PACKAGE}dist/filters/chromium-mv3/declarative/ruleset_${id}/ruleset_${id}.json`)))
    // Las que sustituyen archivos necesitan recursos de la extensión de AdGuard
    .filter((rule) => !rule.action.redirect?.extensionPath)
    .map(({ metadata: _, ...rule }) => rule);
  writeFileSync(at(`${OUT}list-${id}.json`), JSON.stringify(rules));
}
copyFileSync(at(`${PACKAGE}LICENSE`), at(`${OUT}LICENSE-AdGuard.txt`));
writeFileSync(at(`${OUT}manifest.json`), JSON.stringify({
  manifest_version: 3,
  name: "Bloqueador de anuncios de ORVIA",
  version: "1.0",
  version_name: `AdGuard ${version}`,
  description: "Listas de AdGuard (https://github.com/AdguardTeam/AdguardFilters), GPL-3.0",
  permissions: ["declarativeNetRequest"],
  host_permissions: ["<all_urls>"],
  declarative_net_request: {
    rule_resources: LISTS.map((id) => ({ id: `list-${id}`, enabled: true, path: `list-${id}.json` })),
  },
}, null, 2));
