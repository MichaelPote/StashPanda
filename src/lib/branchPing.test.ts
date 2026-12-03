import { describe, expect, it } from "vitest";
import type { RefEntry } from "@/lib/bindings";
import { branchNames, keysToOpen, newBranches } from "./branchPing";

function local(short: string): RefEntry {
  return { fullName: `refs/heads/${short}`, short, kind: { type: "localBranch" } } as unknown as RefEntry;
}
function remote(remoteName: string, name: string): RefEntry {
  return {
    fullName: `refs/remotes/${remoteName}/${name}`,
    short: `${remoteName}/${name}`,
    kind: { type: "remoteBranch", remote: remoteName },
  } as unknown as RefEntry;
}
function tag(short: string): RefEntry {
  return { fullName: `refs/tags/${short}`, short, kind: { type: "tag", annotated: false } } as unknown as RefEntry;
}

describe("branchNames", () => {
  it("names the local and remote branches, not the tags", () => {
    expect([...branchNames([local("main"), remote("origin", "main"), tag("v1")])]).toEqual(["refs/heads/main", "refs/remotes/origin/main"]);
  });
});

describe("newBranches", () => {
  const before = branchNames([local("main"), remote("origin", "main"), remote("origin", "dev")]);

  it("finds the branches that were not there before, local and remote, and no tags", () => {
    const after = [local("main"), local("spike"), remote("origin", "main"), remote("origin", "dev"), remote("origin", "feature/sms"), tag("v2")];
    expect(newBranches(before, after).map((r) => r.short)).toEqual(["spike", "origin/feature/sms"]);
  });

  it("finds nothing when nothing changed, or a branch was only deleted", () => {
    expect(newBranches(before, [local("main"), remote("origin", "main"), remote("origin", "dev")])).toEqual([]);
    expect(newBranches(before, [local("main"), remote("origin", "main")])).toEqual([]);
  });

  it("leaves out every branch of a remote that had none before", () => {
    const after = [local("main"), remote("origin", "main"), remote("origin", "dev"), remote("upstream", "main"), remote("upstream", "next")];
    expect(newBranches(before, after)).toEqual([]);
  });

  it("still finds a new branch on a known remote when another of its branches was deleted", () => {
    // origin/dev was there before, so origin is not a new remote, even with origin/main gone.
    const after = [local("main"), remote("origin", "dev"), remote("origin", "hotfix")];
    expect(newBranches(before, after).map((r) => r.short)).toEqual(["origin/hotfix"]);
  });
});

describe("keysToOpen", () => {
  it("opens the local section and each folder of a local branch, outermost first", () => {
    expect(keysToOpen(local("fix/login/timeout"))).toEqual(["local", "folder:local:fix/", "folder:local:fix/login/"]);
    expect(keysToOpen(local("main"))).toEqual(["local"]);
  });

  it("opens the remotes section, the remote and the folders of the branch's name on the remote", () => {
    expect(keysToOpen(remote("origin", "feature/sms"))).toEqual(["remotes", "remote:origin", "folder:remote:origin:feature/"]);
    expect(keysToOpen(remote("up/stream", "main"))).toEqual(["remotes", "remote:up/stream"]);
  });

  it("opens nothing for a tag", () => {
    expect(keysToOpen(tag("v1"))).toEqual([]);
  });
});
