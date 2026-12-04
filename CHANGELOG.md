# Changelog

Every change to StashPanda, newest first. Each commit adds its line under Unreleased, and a
release moves those lines under its version number.

## Unreleased

## 0.6.14 (2026-12-05)

- Show Git's own error, such as the prompt to remove `index.lock`, when Git stops before reading what StashPanda sends it, as a long commit message or a large staged selection. StashPanda could show "Broken pipe" instead

- Use the `HostName`, `User` and `Port` that `~/.ssh/config` gives a `Host` alias when a repository is opened over SSH through that alias. StashPanda used to look the alias itself up as a server name, so the open failed with "failed to lookup address information", unless the real address and user were typed into the repository's settings

## 0.6.13 (2026-12-03)

- Point out a branch that a fetch, pull or sync brought in, the automatic fetch included: the Branches panel opens the folder it is in and draws a pill in its lane colour around its row, which fades away over ten seconds. The branches of a remote fetched for the first time are not pointed out, since every one of them is new
- Say what changed when "Ignore whitespace" or "Ignore CR at EOL" leaves a changed file's diff empty, instead of "No differences to show": for example "Line endings changed from CRLF to LF on 40 lines", indentation changed from tabs to spaces, whitespace removed from the end of lines, or a line break added at the end of the file
- Keep a dialog's contents inside the dialog: a long commit subject in a commit dropdown, such as the one in Move Tag, widened its column past the dialog's edge, taking the notes under it along. The subject is now cut short with "…", and the text under it wraps

## 0.6.12 (2026-11-27)

- Show core.sshCommand in Repository Settings as an explained setting, with the key file it names shown under it and a list of the keys in ~/.ssh to choose from, so the SSH key Git uses for a repository can be seen, changed and removed there. It used to be an unexplained row under Other settings

## 0.6.11 (2026-11-27)

- Add "Try another key" to the SSH Diagnosis dialog: it lists the private keys in ~/.ssh where Git runs, logs in with one at a time, and sets a key that works for the repository (the setting core.sshCommand in the repository's own config), so a remote that refused Git's key can be fixed without editing the SSH config by hand
- Match removed lines to added lines in the background for a large diff, so every block is matched properly however large the diff is: the diff shows at once, and its changed-word marks and side-by-side curves settle a moment later
- Offer Diagnose… on a fetch, pull or push that Azure DevOps refused with "Public key authentication failed": the button only appeared for the wording other servers use
- Stop a repository counting as busy, and its changes waiting, while its commit history is saved for the next start: after the first load of a long history, "Updating the commit graph…" stayed for a moment with the commits already on screen
- Fix the window freezing for seconds when a commit with a large diff is selected: matching removed lines to added lines is now bounded for the whole diff, and a run of lines changed in the same way is matched at once
- Give a commit, a branch and a tag the same operations in their right-click menus. A tag now has Merge, which only branches and the commit's own row had. A branch or tag in the Branches panel now has Cherry-pick, Revert and Reset, as its pill in the commit graph has. The pill of a tag that only a remote has now also has the commit's operations (Checkout, Create Branch Here, Merge and the rest), beside Fetch and Remove
- Add Rename Remote Branch… to the right-click menu of a remote branch, in the Branches panel and on its pill in the commit graph. One push creates the new name and deletes the old one together, and local branches that tracked the old name then track the new one. Nothing is renamed when the remote already has the new name, or has commits on the branch that have not been fetched
- Add Compare with Working Tree to the right-click menu of a file in a commit's list: a dialog shows that commit's version of the file against the file as it is on disk now
- Fix a remote branch inside a folder in the Branches panel not being indented under its folder, as a local branch is
- Stop one very long line, such as minified code, slowing the whole window down: a line over 500 characters is now shown without syntax colours in the diff, in Blame and in the merge editor. "Longest line with syntax colours" on the Diff page of Settings changes the length

## 0.6.10 (2026-11-25)

- Comparing tags with the remotes, which happens when a repository opens and after each fetch, pull and push, uses a remembered passphrase and never opens a dialog: without one, tags are shown as not checked until a fetch, pull or push has asked for the passphrase
- Ask once for an SSH key's passphrase when several Git commands need it at the same time, as when a tag dialog checks more than one remote, instead of once per command
- Fetch, pull, push and clone with an encrypted SSH key now work: Git's own ssh asks StashPanda for the key's passphrase, which is taken from the passphrases StashPanda remembers or asked for in a dialog that can remember it until StashPanda closes or in the system keychain. This also works for a repository inside WSL opened from Windows
- Ask in a dialog for the user name and password of an HTTPS remote, the password of an SSH server, and whether to connect to a server ssh has not seen before, instead of failing. These are passed on to Git and not remembered
- An automatic fetch uses a remembered passphrase but never opens a dialog
- Offer to remember the passphrase when generating or importing an SSH key
- Show a spinner in place of a repository's tab icon while it is busy: during a fetch, pull, push or sync, during a commit, checkout or any other change that takes more than a moment, and while its commit graph has been loading or updating for more than two seconds. Tabs behind the active one show it too
- Say "Updating the commit graph…" in the status bar when the commit graph has been busy for more than two seconds, so it is clear why hiding a branch or a new commit does not show at once
- Fix the commit graph going back to an older state, without a branch or commit just made, when that was made while Refresh was still reading a long history: only one load of a repository's graph runs at a time now
- Fix StashPanda on Windows ending before its window showed when another copy had been left open across an update of the WebView2 runtime: each runtime version now has a data folder of its own, a debug build has its own too, and folders no running copy uses are removed at start-up
- Fix a repository opened with a double-click in the Repositories list showing its commit history as it was when last open, without the checked-out branch or new commits, and never updating: the two clicks opened it twice. A repository can now only be opened once at a time
- Check Git for changes again when a tab restored at start-up is shown for the first time
- Add an "Also delete origin/feature" tick box to Delete Branch…, which deletes the remote branch of the same name that the branch tracks; when there is none, the box is greyed out and says why
- Open Generate Key… and Import Key… for SSH keys each in a dialog of its own as well, so the SSH Keys page no longer has any form above the list of keys
- Open Copy to…, Export… and Change passphrase… for an SSH key each in a dialog of its own, instead of a form above the list of keys that was easy to miss
- Fix the More Actions menu of an SSH key never appearing: it was drawn above the top of the window
- Fix the Console drawing the SSH check's shell script over the rows around it: a command line with line breaks now shows the first line of that argument and how many lines were left out
- Show as many branch and tag pills on a commit row as fit beside its message, keeping 8rem for the message, instead of at most three before the +N pill
- Run the GitHub build only for a version tag or a run started by hand, not for pushes to main or pull requests

## 0.6.9 (2026-11-12)

- Name the branch a tag's commit is on in the commit graph in the tag's tooltip
- Stop marking tags as not pushed after a push from outside the app carried them, and ask the remotes about tags again on Refresh
- Scroll about 55px per mouse wheel notch on Windows, like other Windows apps, instead of 100px, with a short animation

## 0.6.8 (2026-11-02)

- Update Tauri to 2.12, with its updater, process and opener plugins, so Windows updates are unpacked with version 9 of the zip library instead of version 4

## 0.6.7 (2026-11-02)

- Mark tags that are only here with ↑ and tags only on a remote with ↓, in the local and remote pill styles, with a setting to compare against every remote or only the default one
- Show or hide every branch at once from the right-click menu of the Local Branches and Remotes headings, each remote and each branch folder, and every tag from the Tags heading's
- Show stashes in the commit graph as pills on the commit each was made on, switched on one at a time or all at once from the Branches panel, and select that commit when a stash is clicked
- Hide or show a local branch and the remote branch it tracks together, with a setting to switch them separately
- List branches in folders by the last part of their names, with a setting to show the whole name
- Draw stashes with a shopping bag: the Stash button, the Stashes heading and the stash pills in the commit graph
- Leave out the branch pills' tooltips in the commit graph, which only repeated the ref's full name

## 0.6.6 (2026-10-29)

- Give the error and warning bars a full-size Close key in their own colour, keys the size of the merge banner's, and a larger icon at the top
- Toggle the commit list's columns and column headings from a right-click on the Commits pane's header, which also counts the rows selected when there is more than one
- Enable the Push button again as soon as a push or sync finishes, instead of only after something else redraws the toolbar

## 0.6.5 (2026-10-29)

- Rename and move tags from their right-click menu, choosing the commit from a searchable list, and remove, rename or move them on remotes too, with each remote checked in the background for whether it has the tag
- Offer to move a tag in Create Tag only when the name is already taken, saying which commit it moves from

## 0.6.4 (2026-10-28)

- Make a draft release from a run of the build started by hand, for the version in package.json
- Build the installers on GitHub only for a version tag or a run started by hand; other pushes run just the tests
- Take each GitHub release's notes from CHANGELOG.md, whose Unreleased section npm version now turns into the version's
- Give the SSH Keys page a tab for Windows, each WSL distro and each server, and a Copy to… button that never replaces a key
- Never overwrite a key or its .pub file when exporting, generating or importing one
- Stop a long menu scrolling the whole window up when the pointer moves over its items
- Keep the chosen file when clicking the commit that is already selected
- Use medium-weight text on every button
- Add Refresh Window to the Developer menu of debug builds
- Push every branch that tracks a remote branch at once, from the Repository menu or an optional toolbar button
- Ink branch names in the right-click menus in their lane colour
- Share the commit's menu items with the branch and tag menus, which gain Add Tag, Cherry-pick, Revert and Reset
- Start the toolbar with Repository Settings and Settings on the right, Fetch before Refresh, and no Sync
- Add an SSH Diagnosis dialog, opened from the notice when a remote refuses Git's SSH key
- Make the conflict buttons stand out as large keys: yellow, with a red Abort, a purple Merge Editor and an accent-coloured Open, and Take buttons named after each branch's last part and the side it is shown on
- Give the window the same App User Model ID as the Start menu shortcut
- Treat a drive letter mapped to WSL as the WSL folder it points to

## 0.6.3 (2026-10-26)

- Remove the banner image from the top of the README
- Update the app automatically from the GitHub releases
- Add a Repository Settings dialog for Git's own settings

## 0.6.2 (2026-10-25)

- Let the remotes test allow the remote HEAD ref newer Git creates at each fetch
- Add, edit, rename and remove remotes from the app
- Attach every installer to the release, and let a rerun finish a half-made one
- Emboldened the early development warning.

## 0.6.1 (2026-10-25)

- Documentation update
- Add an AI disclosure
- Update russh to 0.64.1
- Drop the shadcn-vue package and update Vite, clearing the npm security alerts
- Added repo banner
- Create a draft GitHub Release with the installers for each version tag
- Push tags from the app, sort annotated tags by date, and show a tag's annotation on hover
- Recognise newer Git's autostash conflict message, and fix the tests on GitHub's runner
- Prepare for public release: MIT licence, new identifier, rewritten docs and screenshots
- Clear the web view's caches in debug builds, and stop WebView2 downloading components
- Give the Add Repository tabs borders and the accent colour, and reword some messages
- Read the Windows mirror folder from a .env file, and clear old builds
- Use the new app icon, and rebuild the .exe's icon when it changes

## 0.6.0 (2026-10-25)

- Rename branches on the remote, push to new branches, and choose syntax colours

## 0.5.0 (2026-10-22)

- Let the commit message use the Files panel's whole width when expanded
- Replace the native title tooltips with the app's own, and drop the pedantic ones
- Make the Console's Clear a text button and its close button an X
- Give every toolbar button a proper tooltip: its name, then what it does
- Fit the diff's line-number gutter to the lines it numbers, down to the bottom
- Search the commits from a box in the Commits panel's header
- Add a Zoom setting, on the General page now called Appearance
- Draw the 12px icons on whole pixels, so their lines come out solid
- Give the window the theme's background colour instead of white
- Load only the tab on screen when the app starts
- Show each repository's checked-out branch in the Repositories list
- Show a running fetch, pull, push or sync on its toolbar button
- Keep every panel header on one line
- Save toolbar changes with the rest of Settings, and drop them on Cancel
- Let the commit list show only the columns and author details wanted
- Tidy the Branches panel's indentation, tracking labels and badges
- Put the side-by-side diff's divider on the new side's border
- Make stopping npm run win:ux stop Vite and the sync loop
- Make the whole gap between the sides of the side-by-side diff drag the divider
- Fade a removed line's text in the unified diff
- Leave a gap before the lanes when the graph is drawn inside the commit message column
- Add a setting to hide the commit list's column headings, and put the commit message first
- Indent branch folders a level deeper, and shrink long branch names from the left
- Let Merge and Rebase stash uncommitted changes instead of refusing to start
- Add "Fast-forward to origin/…" to a local branch's menu

## 0.4.0 (2026-10-21)

- Show the app's real version in the About dialog
- Add a GitHub Actions workflow that tests and builds the Linux and Windows installers
- Build only the NSIS installer on Windows, not the MSI
- Prepare StashPanda for macOS: finding Git, PATH, the menu bar and quitting
- Fit the commit table's columns into the room there is, so the messages always show
- Ignore a second click on Sync or Push while the first is getting ready
- Report a rebase as done when only an extra branch could not be moved with it
- Lead failure messages with Git's reason instead of its progress output
- Remove remote branches that were deleted on the server when fetching
- Push where git push would, explain refused pushes, and add Push To with a checked force push
- Warn when the new remote branch named in the Push dialog already exists
- Refuse to change a branch other than the one the dialog named
- Refuse to delete a remote branch that has commits this repository has not fetched
- Keep merge commits when pull.rebase is set to merges
- Wait for Git before closing the window, and recognise a rebase that was cut off
- Add a setting that draws the graph inside the commit message column
- Show what each Git command does at the start of its console row
- Add a script that builds test repositories on a server for trying push and pull

## 0.3.0 (2026-10-16)

- Set a branch's upstream as its own step, so a locked config cannot leave it half done
- Record the Git command review and the push.default dialog in the docs
- Fix the Git command bugs found in review, and ask before pushing to another branch name
- Bump the version everywhere with npm version
- Record the branch, toolbar and colour work in the docs
- Size the lane graph column to the lanes again when their number changes
- Turn off the browser's right-click menu and keyboard shortcuts
- Let the toolbar be customised
- Start a graph's automatic lane colours from the repository's colour
- Stop the dev server reloading the app when an agent's worktree changes
- Check out a branch by double-clicking its pill in the graph
- Take the lane colours from the Stashpanda Design System
- Choose a branch's upstream and delete remote branches from the branch menu
- Run only the tests in src
- Branch folders and heading menus in the Branches panel
- Mark the checked-out branch's pill with a HEAD ring and a sheen

## 0.2.0 (2026-10-14)

- Let dialogs fill the window
- Keep a diff's syntax colours to its own language while the next file loads
- Show an added or deleted file's diff unified, whatever layout is chosen
- Give the toolbar's Commit button its fill's text colour
- Choose colours for branches, tags and repositories

## 0.1.0 (2026-10-14)

- Record the merge editor's check in the Windows app
- Give the merge editor's panes the app's thin scroll bars
- Forget dismissed differences and opened folds when the merge editor moves to another file
- Record the merge editor's additions in the docs
- Find in the merge editor, and start it at the first conflict
- Add Vitest and unit tests for the merge editor and diff helpers
- Show empty conflicts, mark the scroll bars, and name the stash in the merge editor
- Report a conflicted file's marker length and which line ending to save it with
- Dismiss a difference and fold unchanged lines in the merge editor
- Fall back to a fresh cat-file when the long-lived one cannot find a conflict's version
- Record the merge editor in the docs
- Resolve a conflicted file in a three-pane merge editor
- Read a conflict's versions by object ID, not by stage name
- Read, save and restore a conflicted file for the merge editor
- Write a file in place on every transport
- Make the diff's added and deleted backgrounds a touch stronger
- End a diff band's gradient in its lines' own background
- Close the gaps between neighbouring diff bands
- Outline only whole insertions and deletions in the side-by-side curves
- Syntax colours and Find in the Blame dialog
- Draw the current Find match in the same dimmer purple as the others
- Find in a diff view with Ctrl+F
- Make the fill of a diff band with lines on both sides a touch stronger
- Leave merges that did not change a file out of its history
- Match each removed line with the added line most like it
- Let changed-word highlights reach 1px past their text on every side
- Draw each run of changed words as one highlight
- Fade a diff band's edges towards its block of lines
- Keep the diff curves inside the rows, and bring each band's point onto its line
- Join the two sides of the side-by-side diff with curves
- Plan the three-pane merge editor in milestone 3
- Record milestone 3 in the docs
- Colour the code in the diff by its language
- Finish a merge from the Commit dialog, select the next conflict, and clean the Console
- Merge conflict resolution, Merge and Rebase
- Resolve merge, rebase, cherry-pick and revert conflicts, with Continue, Skip and Abort
- Merge the file history and blame views
- Fetch automatically, reconnect SSH with backoff, and recover a graph whose load failed
- Add file history and blame views
- Select the first file when a commit or the working tree is selected
- Show standard error in the Console's Log mode, where push and fetch report
- Keep Add Repository from opening under another dialog, and add a WebView2 debug port
- Ask for a password, not a default key's passphrase, when the server takes passwords
- Record the rest of milestone 1 in next-steps.md and architecture.md
- Make the Git common directory absolute, and explain greyed-out key actions
- Merge the incremental graph refresh, early paints and Find
- Merge the SSH keys page, SSH prompts and keychain passphrases
- Refresh the graph incrementally, paint large caches and live loads early, and add Find
- Add the SSH Keys page, SSH prompts on open, and passphrases in the system keychain
- Show the watcher in the status bar from the start, and after a reload
- Stop polling when the repository's activity sender is gone, instead of spinning
- Watch remote repositories with inotifywait, batch WSL refreshes, and pin cat-file
- Finish milestone 2: reset, cherry-pick, revert, rename, line staging and file actions
- Run the tests on Windows, and fix dialogs and selects in the Linux build
- Add Sync and Clone, success messages in the status bar, and ClearType fixes
- Add Fetch and Push, Commit & Push, and progress in the status bar
- Add Pull with streamed progress and Stop, and stop commands cleanly
- Ignore TypeScript build output, and bring next-steps.md up to date
- Redesign ref pills and lane colours, name merge parents, restyle the toolbar
- Hide the Windows console window and copy Rust changes in ux mode
- Make dialogs resizable with one shared layout, and edit library entries
- Add a Log mode to the Console, and keep less command output
- Keep remembered UI state in the SQLite database
- Add a Settings dialog, with diff font, size and tab width settings
- Add stashes: save, apply, pop and drop
- Show the file name and its folder as columns in the Files panel
- Keep the case of folder names in the Files panel headings
- Size the Author, Date and ID columns to their contents
- Keep the commit graph's dots centred on their rows
- Add a diff line height setting and tighten the diff rows
- Move the commit header's More toggle under the date
- Keep the View > Theme ticks in step with the theme setting
- Bundle the fonts with the app instead of loading Google Fonts
- Branch show and hide in the graph, file grouping and sorting, and UI fixes
- Make the Commit dialog larger and darken the dialog background
- Stop the Windows scripts exiting when port 1420 is free
- Add the Commit dialog and multi-select in the file lists
- Fix every clippy warning
- New design system. Windows build improvements
- Add stage, unstage, discard and commit operations
- initial commit
