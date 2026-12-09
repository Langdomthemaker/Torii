// Termii sample data for look.sh (shapes match apps/termii/src/main.rs dispatch).
{
const icon = id => `${LOOK_ROOT}/apps/${id}/web/icon.svg`;
const C = (cat, cmd, level, what, pic, example, tried = false) => ({ cat, cmd, level, what, pic, example, tried });
window.FIX = {
  accent: { bg: '#e8b4a0', fg: '#2b160d' },
  commands: [
    C('Look around', 'ls', 'Beginner', 'Lists what is in the folder you are in.', 'Like opening a folder in Dolphin, but as text.', 'ls ~', true),
    C('Look around', 'pwd', 'Beginner', 'Says which folder you are in right now.', 'The "you are here" dot on a map.', 'pwd', true),
    C('Look around', 'cd', 'Beginner', 'Moves you into another folder.', 'Double-clicking a folder.', 'cd ~/Downloads'),
    C('Files', 'cp', 'Beginner', 'Copies a file.', 'Ctrl+C then Ctrl+V.', 'cp notes.txt notes-copy.txt'),
    C('Files', 'mv', 'Beginner', 'Moves or renames a file.', 'Dragging a file somewhere else.', 'mv old.txt new.txt'),
    C('Search', 'grep', 'Getting there', 'Finds lines that contain a word.', 'Ctrl+F for many files at once.', 'grep -r Torii ~/.config'),
    C('Power moves', 'sudo', 'Careful', 'Runs one command as the administrator.', 'The password prompt before installing something.', 'sudo -v'),
    C('Network', 'ping', 'Beginner', 'Checks if another computer answers.', 'Knocking on a door.', 'ping -c 3 debian.org'),
    C('Software', 'apt', 'Getting there', 'Installs and updates programs.', 'Storii, as a command.', 'apt list --installed | head'),
    C('Gaming', 'mangohud', 'Beginner', 'Shows FPS on top of a game.', 'A speedometer for games.', 'mangohud --version'),
  ],
  rank: { name: 'Explorer', tried: 2, total: 64 },
  drivers: { text: 'Your NVIDIA card needs its driver', more: 'Takes about two minutes. Games run much faster after.' },
  apps: [
    { id: 'storii', name: 'Storii', what: 'Get apps and games', icon: icon('storii') },
    { id: 'decorii', name: 'Decorii', what: 'Wallpapers and colors', icon: icon('decorii') },
    { id: 'tunii', name: 'Tunii', what: 'Settings', icon: icon('tunii') },
    { id: 'gamii', name: 'Gamii', what: 'Make games run better', icon: icon('gamii') },
    { id: 'mendii', name: 'Mendii', what: 'Fix problems, go back in time', icon: icon('mendii') },
    { id: 'termii', name: 'Termii', what: 'Learn the terminal', icon: icon('termii') },
  ],
  try: cmd => ({ ran: cmd, out: 'Desktop  Documents  Downloads  Music  Pictures  Videos  Wallpapers', ok: true, note: 'Nice, that worked', rank: { name: 'Explorer', tried: 3, total: 64 } }),
  lessons: [{ id: 'look', title: 'Look around', about: "Where am I, what's here, and how to move between folders.", steps: 7, done: true },
    { id: 'files', title: 'Make and move files', about: 'Folders, empty files, copies, renames and deleting.', steps: 6, done: false },
    { id: 'read', title: 'Read files', about: 'Show a file, just the start or end, and count lines.', steps: 4, done: false },
    { id: 'find', title: 'Find things', about: 'Search inside files and find files by name.', steps: 4, done: false },
    { id: 'pipes', title: 'Save output and chain commands', about: 'Write output into files and pass it from one command to the next.', steps: 6, done: false }],
  lessonStart: { id: 'files', title: 'Make and move files', cwd: '', files: ['inbox/', 'inbox/old.txt', 'inbox/report.txt'], steps: [
    { say: '<code>mkdir</code> makes a folder (make directory).', try: 'mkdir work' },
    { say: '<code>touch</code> makes an empty file. Put one in the new folder.', try: 'touch work/plan.txt' },
    { say: '<code>cp</code> copies: first what, then where to. A folder as the target keeps the name.', try: 'cp inbox/report.txt work/' },
    { say: '<code>mv</code> moves, and renaming is just moving to a new name.', try: 'mv inbox/old.txt old-draft.txt' },
    { say: "<code>rm</code> deletes. There's no trash in the terminal: it's gone for good. Here that's fine.", try: 'rm old-draft.txt' },
    { say: 'A folder with things in it needs <code>-r</code>.', try: 'rm -r inbox' }] },
  lessonRun: a => ({ out: a.line.startsWith('ls') ? 'inbox  work' : '', ok: true, passed: true, finished: false, cwd: '', files: ['inbox/', 'inbox/old.txt', 'inbox/report.txt', 'work/', 'work/plan.txt'] }),
};
}
