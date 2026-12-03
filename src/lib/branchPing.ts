/**
 * A short-lived highlight on a branch that a fetch, pull or sync brought in: the Branches panel
 * opens the folders it sits in and draws a pill in its lane colour around its row, which fades to
 * nothing over `BRANCH_PING_MS`.
 */
import type { RefEntry } from "@/lib/bindings";

/** How long a new branch's pill takes to fade out. Keep in step with `.branch-ping` in index.css. */
export const BRANCH_PING_MS = 10_000;

/** Key of the Branches panel's folders of local branches, before the folder's path (`feature/`). */
export const LOCAL_FOLDER_KEY = "folder:local:";

/** Key of the Branches panel's folders of one remote's branches, before the folder's path. */
export function remoteFolderKey(remote: string): string {
  return `folder:remote:${remote}:`;
}

const isBranch = (r: RefEntry): boolean => r.kind.type === "localBranch" || r.kind.type === "remoteBranch";

/** Full names of the local and remote branches in `refs`. */
export function branchNames(refs: readonly RefEntry[]): Set<string> {
  return new Set(refs.filter(isBranch).map((r) => r.fullName));
}

/**
 * The branches in `refs` that `before` does not name, in the order `refs` lists them. A remote
 * none of whose branches `before` names is new itself (just added, or never fetched), and its
 * branches are left out: every one of them is new, and opening all their folders would bury the
 * list rather than point at anything.
 */
export function newBranches(before: ReadonlySet<string>, refs: readonly RefEntry[]): RefEntry[] {
  const knownRemotes = new Set<string>();
  for (const r of refs) {
    if (r.kind.type === "remoteBranch" && before.has(r.fullName)) knownRemotes.add(r.kind.remote);
  }
  return refs.filter((r) => {
    if (!isBranch(r) || before.has(r.fullName)) return false;
    return r.kind.type !== "remoteBranch" || knownRemotes.has(r.kind.remote);
  });
}

/**
 * Keys of everything in the Branches panel that must be open for `entry`'s row to show: its
 * section (`local` or `remotes`), for a remote branch the remote's own group (`remote:origin`),
 * then each folder its name is in, outermost first. A remote branch's folders come from its name
 * on the remote: `origin/fix/login` is in `fix/`.
 */
export function keysToOpen(entry: RefEntry): string[] {
  if (entry.kind.type === "localBranch") return ["local", ...folderKeys(LOCAL_FOLDER_KEY, entry.short)];
  if (entry.kind.type !== "remoteBranch") return [];
  const remote = entry.kind.remote;
  const prefix = `${remote}/`;
  const name = entry.short.startsWith(prefix) ? entry.short.slice(prefix.length) : entry.short;
  return ["remotes", `remote:${remote}`, ...folderKeys(remoteFolderKey(remote), name)];
}

function folderKeys(keyPrefix: string, name: string): string[] {
  const parts = name.split("/").slice(0, -1);
  return parts.map((_, i) => `${keyPrefix}${parts.slice(0, i + 1).join("/")}/`);
}
