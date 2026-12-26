/**
 * The Keeper's desktop view: the story map, the current node, the five senses of its stage,
 * the table of investigators, picture slots, music, ambience and effect slots, the Keeper's
 * notes, and the feed.
 *
 * Contents:
 * - start, onKey, poll, render: the page's loop and its keys
 * - ageMessage: when the taskbar's message goes away
 * - keepTyping, restoreTyping: what a redrawn window keeps
 * - renderLobby: choosing or creating a campaign
 * - renderMap, renderNode, renderSenses, renderTable, renderPictures, renderSounds, renderShown,
 *   renderNotes, renderFeed: one function for each window
 * - sceneHtml, scenePlan, setScene, followScene: setting the current node's scene in one click
 * - renderMixer, channelRow, onVolume: the window that shows what is playing
 * - renderClues: the story's clues, each hidden, hinted or found
 * - phoneRows: what each investigator's phone privately holds
 * - oneButton: the button that sends one thing to one phone, with its list of names
 * - currentPlace: the current node and the stage it is under
 * - notesHtml: Keeper notes as paragraphs and small headings
 * - mapGroups, layoutStage, drawStageMap, mapBox, arrowTo: one stage of the story as a diagram
 *   around its hub
 * - drawRowMap, layoutMap: a small story as a diagram in rows
 * - nodeLinks: the nodes a node leads to
 * - centreMap: keeping the current node in view
 * - act: every button's action, by name
 * - uploadPicture, playCue: filling a picture slot or a note, and playing a sound slot
 * - startVideo, startAudio, onPlayerMessage, isPlaying, resumeChannel, failChannel, endChannel,
 *   stopChannel, closePlayer, setLevel, tellYoutube, postToYoutube: the three sound channels
 * - onPaste, keepWords, keepNote: keeping a pasted or dropped picture, link or piece of text
 * - onDragStart, onDragOver, onDragLeave, onDrop, endDrag: dragging and dropping
 * - dropPlan, windowPlan: what a drop would do where the pointer is
 * - dropPicture, dropPortrait, dropOnPhones, dropOnOnePhone, dropOnCue, dropOnNotes: what each
 *   place does with a drop
 * - sureToReplace, markDrop, carried, droppedWords, inField: helpers of the drops
 * - readLayout, moveWindow, movedLayout, placeWindows: where the Keeper put the windows
 * - readFolded, readVolumes: the windows the Keeper folded, and each channel's volume
 * - openEditor, importStory, labelEditor: the story file editor
 * - openGaps: the list of what the campaign is still missing
 * - openJoinQr: the QR code that phones read to join
 */

/**
 * Description: The names under which the browser keeps the key, the open campaign, the folded
 * windows, the places of the windows, the channels' volumes and the AUTO switch.
 */
const SAVED_KEY = 'phoenix.keeperKey';
const SAVED_CAMPAIGN = 'phoenix.campaign';
const SAVED_FOLDED = 'phoenix.folded';
const SAVED_LAYOUT = 'phoenix.layout';
const SAVED_VOLUMES = 'phoenix.volumes';
const SAVED_AUTO_SCENE = 'phoenix.autoScene';

/** Description: How often the page asks the server for the campaign, in milliseconds. */
const POLL_MS = 2000;

/** Description: The least width of a map drawn in rows, and the room one box takes in a row. */
const MAP_WIDTH = 560;
const MAP_BOX_ROOM = 104;

/** Description: The largest picture a slot takes, in bytes. The server has the same limit. */
const MAX_PICTURE_BYTES = 16 * 1024 * 1024;

/** Description: The campaign's windows, each drawn into the element with the id w- and its name. */
const WINDOWS = ['map', 'table', 'notes', 'node', 'clues', 'senses', 'pictures', 'sounds', 'shown', 'feed', 'clock', 'timeline'];

/** Description: The windows of each of the three columns, top to bottom, until the Keeper moves one. */
const DEFAULT_LAYOUT = [['node', 'clues', 'pictures'], ['map', 'table', 'notes'], ['clock', 'timeline', 'shown', 'senses', 'sounds', 'feed']];

/** Description: The three sound channels, each a sound slot's kind with its name on the screen. */
const CHANNELS = [['music', 'MUSIC'], ['ambience', 'AMBIENCE'], ['sound', 'EFFECTS']];

/** Description: Each channel's volume, from 0 to 100, until the Keeper changes it. */
const DEFAULT_VOLUMES = { music: 70, ambience: 50, sound: 80 };

/** Description: How long a cue takes to fade out, and the time between two steps of the fade, in milliseconds. */
const FADE_MS = 1000;
const FADE_STEP_MS = 50;

/** Description: The address YouTube's embedded player is loaded from and sends its messages from. */
const YOUTUBE = 'https://www.youtube.com';

/** Description: The time between two greetings to a YouTube player, in milliseconds, and how many are sent. */
const GREET_MS = 250;
const GREET_TRIES = 40;

/** Description: The data type that marks a drag which began on this page. */
const DRAG_TYPE = 'application/x-phoenix';

/** Description: The five senses in the order the SENSES window shows them, each with its label. */
const SENSE_ROWS = [['sight', 'SEE'], ['hearing', 'HEAR'], ['smell', 'SMELL'], ['touch', 'FEEL'], ['taste', 'TASTE']];

/** Description: The actions that change only this page, so they redraw without asking the server. */
const LOCAL_ACTS = ['step', 'arm', 'stage', 'fold', 'resetlayout', 'playcue', 'stopcue', 'autoscene', 'pickone'];

/** Description: The actions that ask for a second click before they throw something away. */
const SURE_ACTS = ['delnote', 'clearpic', 'example', 'closeeditor'];

/** Description: The action that pressing Enter runs in each field, by the field's id. */
const ENTER_ACTS = { 'key': 'key', 'new-name': 'create', 'cue-name': 'addcue', 'pic-name': 'addpic', 'note-title': 'addnote', 'note-url': 'addnote' };

/** Description: What the Keeper reads when no phone can reach the server. */
const PHONES_CLOSED = 'The server is listening on this computer only, so no phone can reach it. '
  + 'Stop it and start it with bash tools/run-table.sh to let phones on the local network in.';

/** Description: How long a message stays in the taskbar, in milliseconds. */
const MESSAGE_MS = 10000;

/** Description: The most columns a stage's map has under its hub. */
const STAGE_COLUMNS = 5;

/** Description: The fewest nodes that must lead to one node for it to be a stage's hub. */
const HUB_LINKS = 5;

/** Description: The fewest nodes a stage needs before it is drawn around a hub. */
const HUB_STAGE_SIZE = 8;

/**
 * Description: The sizes of a stage's map, in the drawing's own units.
 * Fields:
 * - w, h: a node's box.
 * - hubW, hubH: the hub's box.
 * - gapX: the space between two columns.
 * - pitchY: the distance from one row of a column to the next.
 * - openTop, openPitchY: the top of the first row of opening nodes, and the distance between rows.
 * - margin: the space left and right of the columns.
 */
const BOX = { w: 100, h: 28, hubW: 150, hubH: 34, gapX: 21, pitchY: 52, openTop: 18, openPitchY: 46, margin: 17 };

/** Description: The three colours of the story map: the ground, the lines, and the faint lines. */
const INK = '#0b0b0c';
const PAPER = '#e8e2d4';
const FAINT = '#55524b';

/**
 * Description: Everything the page remembers between two draws.
 * Fields:
 * - key: the Keeper's key, or null until it is typed.
 * - campaignId: the open campaign, or null in the lobby.
 * - snap, raw: the campaign as the server last sent it, and that reply's text.
 * - lobby: the list of campaigns.
 * - drawn: the HTML last drawn, by window, so that an unchanged window is left alone.
 * - step: how much one press of − or + changes a number.
 * - armed: the selected picture slot as kind/slug, or the selected note as note/id.
 * - armedName: the name typed for a slot that does not exist yet.
 * - sure: what a first click asked to throw away, until the second click or another action.
 * - sureAt: when a first drop asked whether to replace a picture.
 * - picking: the thing whose list of names is open, as picture/id or text/words, or null.
 * - drag: what a drag that began on this page is carrying, or null. It holds the kind, which is
 *   window, slot, notepic or text, and the window's name, the slot's key and picture id, the
 *   note's id, or the text.
 * - layout: the windows of each column, top to bottom.
 * - bust: a count for each slot, which makes the browser load a replaced picture again.
 * - editor: the story file editor's state while it is open, with the text it opened with.
 * - message, messageSeen, messageAt: the taskbar's message, the message being timed, and when
 *   its time began.
 * - mapStage: the stage tab the Keeper picked, or null while the map follows the table.
 * - folded: the windows that are folded, by name. The window that shows what is playing is players.
 * - channels: the player on each channel, by the sound slot's kind. A silent channel has none.
 *   A player holds its slot's kind, key, name and link, its element, its audio or frame, its
 *   volume, whether YouTube has answered and has begun, whether it failed, what the row says
 *   about that, and its two timers.
 * - volumes: each channel's volume, from 0 to 100.
 * - autoScene: true while moving the table to a node sets that node's scene.
 * - sceneNode: the node the table was on at the last reply, or null when a campaign opens.
 * - pollTurn, pollApplied: the number of the last request sent, and of the last reply drawn.
 * - offline: true while the server is not answering.
 */
const state = {
  key: null,
  campaignId: localStorage.getItem(SAVED_CAMPAIGN),
  snap: null,
  raw: null,
  lobby: null,
  drawn: {},
  step: 1,
  armed: null,
  armedName: null,
  sure: null,
  sureAt: 0,
  picking: null,
  drag: null,
  layout: readLayout(),
  bust: {},
  editor: null,
  message: '',
  messageSeen: '',
  messageAt: 0,
  mapStage: null,
  folded: readFolded(),
  channels: {},
  volumes: readVolumes(),
  autoScene: localStorage.getItem(SAVED_AUTO_SCENE) === '1',
  sceneNode: null,
  pollTurn: 0,
  pollApplied: 0,
  offline: false,
};

/**
 * Description: The page's three fixed elements: the windows, the panel over them, and the
 * hidden file chooser.
 */
const app = document.getElementById('app');
const overlay = document.getElementById('overlay');
const fileInput = document.getElementById('file');

/** Description: The box that shows where a window being dragged would land. */
const dropSlot = document.createElement('div');
dropSlot.className = 'dropslot';
dropSlot.textContent = 'MOVE HERE';

start();

/**
 * Description: Reads the Keeper's key, connects the page's events and begins polling.
 * Inputs: none.
 * Outputs: none.
 */
function start() {
  const params = new URLSearchParams(location.search);
  if (params.get('key')) {
    sessionStorage.setItem(SAVED_KEY, params.get('key'));
    history.replaceState(null, '', location.pathname);
  }
  state.key = sessionStorage.getItem(SAVED_KEY);

  document.addEventListener('click', event => {
    const target = event.target.closest('[data-act]');
    if (target && !event.target.closest('a')) act(target.dataset.act, target.dataset, target);
  });
  document.addEventListener('keydown', onKey);
  document.addEventListener('paste', onPaste);
  document.addEventListener('input', onVolume);
  window.addEventListener('message', onPlayerMessage);
  document.addEventListener('dragstart', onDragStart);
  document.addEventListener('dragover', onDragOver);
  document.addEventListener('dragleave', onDragLeave);
  document.addEventListener('drop', onDrop);
  document.addEventListener('dragend', endDrag);
  document.addEventListener('mousedown', () => { if (state.drag) endDrag(); });
  fileInput.onchange = () => {
    if (fileInput.files[0] && state.armed) uploadPicture(state.armed, fileInput.files[0]);
    fileInput.value = '';
  };

  poll();
  setInterval(poll, POLL_MS);
}

/**
 * Description: Runs a field's action when Enter is pressed in it, and closes a panel on Escape.
 * Inputs:
 * - event: the keydown event.
 * Outputs: none.
 * Constraints: Enter that only confirms text being composed, as in Japanese input, is left
 * alone. Enter in an empty campaign name makes no campaign. Escape does not close the story
 * file editor, so that its text is not lost.
 */
function onKey(event) {
  if (event.key === 'Escape' && overlay.innerHTML && !state.editor) return act('closeeditor', {});
  if (event.key !== 'Enter' || event.isComposing || event.target.tagName !== 'INPUT') return;
  const id = event.target.id || '';
  if (id === 'new-name' && !event.target.value.trim()) return;
  if (ENTER_ACTS[id]) act(ENTER_ACTS[id], {});
  else if (id.startsWith('url-')) act('savecue', { slot: id.slice(4) });
}

/**
 * Description: Fetches the campaign, or the list of campaigns, and redraws.
 * Inputs: none.
 * Outputs: none.
 * Constraints: a reply that arrives after a newer one has been drawn is dropped. A reply that
 * is the same text as the last one is not parsed again.
 */
async function poll() {
  if (!state.key) return renderKeyPrompt();
  const turn = ++state.pollTurn;
  const campaignId = state.campaignId;
  try {
    const path = campaignId ? `/table/campaigns/${campaignId}` : '/table/campaigns';
    const raw = await api('GET', path, undefined, undefined, true);
    if (turn < state.pollApplied || campaignId !== state.campaignId) return;
    state.pollApplied = turn;
    if (!campaignId) {
      state.lobby = JSON.parse(raw);
    } else if (raw !== state.raw || !state.snap) {
      state.raw = raw;
      state.snap = JSON.parse(raw);
    }
  } catch (error) {
    if (error.status === 401) {
      state.key = null;
      sessionStorage.removeItem(SAVED_KEY);
      return renderKeyPrompt('That key was refused.');
    }
    if (error.status === 404) return act('lobby');
    state.offline = true;
    state.message = error.offline ? 'The server is not answering. Trying again.' : `${error.message} Trying again.`;
    if (state.snap || state.lobby) return render();
    return setHtml('taskbar', `<span class="on">${esc(state.message)}</span>`);
  }
  if (state.offline) {
    state.offline = false;
    state.message = '';
  }
  render();
  followScene();
}

/**
 * Description: Draws the lobby or the campaign's windows. A window is redrawn only when its
 * HTML changed. A redrawn window keeps what was being typed in it and how far it was scrolled.
 * Inputs: none.
 * Outputs: none.
 * Constraints: nothing is drawn while the page has no key, so the key prompt stays on screen.
 * Nothing is drawn while something from this page is being dragged, because redrawing the thing
 * being dragged would end the drag. The page is drawn again when the drag ends.
 */
function render() {
  if (!state.key || state.drag) return;
  ageMessage();
  if (!state.campaignId) return renderLobby();
  if (!state.snap) return;
  if (!document.getElementById('w-map')) {
    const columns = state.layout.map((names, index) =>
      `<div>${index === 2 ? '<div id="players"></div>' : ''}${names.map(name => `<div id="w-${name}"></div>`).join('')}</div>`);
    app.innerHTML = `<div class="area">${columns.join('')}</div>`;
    state.drawn = {};
  }
  renderMixer();
  const html = {
    map: renderMap(), sounds: renderSounds(), node: renderNode(), senses: renderSenses(), pictures: renderPictures(),
    table: renderTable(), notes: renderNotes(), shown: renderShown(), feed: renderFeed(),
    clock: renderClock(), timeline: renderTimeline(),
    clues: renderClues(),
  };
  for (const name of WINDOWS) {
    const holder = document.getElementById(`w-${name}`);
    holder.classList.toggle('folded', Boolean(state.folded[name]));
    if (state.drawn[name] !== html[name]) {
      const kept = keepTyping(holder);
      state.drawn[name] = html[name];
      holder.innerHTML = html[name];
      const bar = holder.querySelector('.tb');
      bar.draggable = true;
      bar.dataset.drag = 'window';
      bar.title = 'Click to fold. Drag to move.';
      restoreTyping(holder, kept);
      if (name === 'map') centreMap();
    }
  }
  renderBars();
  tickTimeline();
}

/**
 * Description: Removes the taskbar's message once it has been shown for MESSAGE_MS.
 * Inputs: none.
 * Outputs: none.
 * Constraints: the message that the server is not answering stays until the server answers.
 */
function ageMessage() {
  if (state.message !== state.messageSeen) {
    state.messageSeen = state.message;
    state.messageAt = Date.now();
  } else if (state.message && !state.offline && Date.now() - state.messageAt > MESSAGE_MS) {
    state.message = '';
    state.messageSeen = '';
  }
}

/**
 * Description: Notes what a window holds that a redraw would lose: text typed in its fields,
 * the field the cursor is in, and how far each scrolling list is scrolled.
 * Inputs:
 * - holder: the window's element.
 * Outputs: the typed values by field id, the focused field with its selection, and the scroll
 * position of each scrolling list in order.
 */
function keepTyping(holder) {
  const active = document.activeElement;
  const typed = Array.from(holder.querySelectorAll('input[id], textarea[id], select[id]'))
    .filter(field => field.tagName === 'SELECT' || field.value !== field.defaultValue)
    .map(field => [field.id, field.value]);
  const focus = active && active.id && holder.contains(active)
    ? { id: active.id, start: active.selectionStart, end: active.selectionEnd }
    : null;
  return { typed, focus, scrolls: Array.from(holder.querySelectorAll('.scroll')).map(list => list.scrollTop) };
}

/**
 * Description: Puts back what keepTyping noted, after the window was redrawn.
 * Inputs:
 * - holder: the window's element.
 * - kept: what keepTyping returned.
 * Outputs: none.
 */
function restoreTyping(holder, kept) {
  const field = id => { const found = document.getElementById(id); return found && holder.contains(found) ? found : null; };
  for (const [id, value] of kept.typed) {
    if (field(id)) field(id).value = value;
  }
  holder.querySelectorAll('.scroll').forEach((list, index) => { list.scrollTop = kept.scrolls[index] || 0; });
  const focused = kept.focus && field(kept.focus.id);
  if (!focused) return;
  focused.focus({ preventScroll: true });
  if (typeof kept.focus.start === 'number' && focused.setSelectionRange) focused.setSelectionRange(kept.focus.start, kept.focus.end);
}

/**
 * Description: Draws the menu bar and the taskbar.
 * Inputs: none.
 * Outputs: none.
 */
function renderBars() {
  const snap = state.snap;
  const host = snap.lanAddress || location.hostname;
  const address = `http://${host}${location.port ? ':' + location.port : ''}/play`;
  const closed = 'The server is listening on this computer only, so no phone can reach it. '
    + 'Stop it and start it with bash tools/run-table.sh to let phones on the local network in.';
  const phones = snap.phonesCanConnect
    ? `<span class="phones" title="${esc(address)}">PHONES OPEN ${esc(address)}</span>`
    : `<span class="phones" title="${esc(closed)}">PHONES CANNOT CONNECT · THIS COMPUTER ONLY</span>`;
  const menubar = `<span>◆ PHOENIX</span><span class="on" title="${esc(snap.campaign.name)}">${esc(snap.campaign.name.toUpperCase())}</span>`
    + `<span>JOIN CODE <b class="on">${esc(snap.campaign.joinCode)}</b></span>${phones}`
    + '<span class="r"></span><button data-act="joinqr">JOIN QR</button><button data-act="gaps">WHAT IS MISSING</button><button data-act="editor">STORY FILE</button><button data-act="lobby">CAMPAIGNS</button>';
  setHtml('menubar', menubar);

  const nodes = snap.story ? snap.story.nodes.length : 0;
  const filled = snap.pictures.filter(picture => picture.filled).length;
  const linked = snap.sounds.filter(sound => sound.url).length;
  const online = snap.investigators.filter(investigator => investigator.online).length;
  const moved = JSON.stringify(state.layout) !== JSON.stringify(DEFAULT_LAYOUT);
  setHtml('taskbar', `<span class="on">TABLE</span><span>${nodes} NODES</span><span>PICTURES ${filled}/${snap.pictures.length}</span>`
    + `<span>SOUNDS ${linked}/${snap.sounds.length}</span><span>PLAYERS ${online}/${snap.investigators.length} CONNECTED</span>`
    + (moved ? '<button data-act="resetlayout" title="Put every window back where it began">RESET THE WINDOWS</button>' : '')
    + dueBadge()
    + (state.message ? `<span class="on" title="${esc(state.message)}">${esc(state.message)}</span>` : ''));
}

/**
 * Description: Asks for the Keeper's key when the page has none.
 * Inputs:
 * - message: a line to show above the field, or nothing.
 * Outputs: none. A prompt that is already on screen is left alone, so a key being typed is
 * not wiped by the next poll.
 * Constraints: the prompt is drawn above an open panel, so that the key can be typed without
 * closing the story file editor and losing its text.
 */
function renderKeyPrompt(message) {
  if (document.getElementById('key') && !message) return;
  setHtml('menubar', '<span>◆ PHOENIX</span><span class="on">KEEPER</span>');
  setHtml('taskbar', '');
  app.innerHTML = '<div class="area"><div class="keyprompt">' + win('KEEPER KEY',
    `<div>${esc(message || 'Type the Keeper key. The server prints it when it starts.')}</div>`
    + '<div class="row" style="margin-top:8px"><input id="key" class="grow" type="password"><button class="primary" data-act="key">OPEN</button></div>')
    + '</div></div>';
}

/**
 * Description: Draws the list of campaigns and the form that makes a new one. A name being
 * typed is kept when the list changes.
 * Inputs: none.
 * Outputs: none.
 */
function renderLobby() {
  if (!state.lobby) return;
  setHtml('menubar', '<span>◆ PHOENIX</span><span class="on">CAMPAIGNS</span>');
  setHtml('taskbar', state.message ? `<span class="on">${esc(state.message)}</span>` : '');
  const list = state.lobby.campaigns.map(campaign =>
    `<button class="exit" data-act="open" data-id="${campaign.id}">${esc(campaign.name)}<small>JOIN CODE ${esc(campaign.joinCode)} · ${esc(campaign.storyTitle || 'no story yet')}</small></button>`).join('');
  const html = '<div class="area"><div>'
    + win('CAMPAIGNS', list || '<div class="sub">No campaign yet. Make one below.</div>')
    + win('NEW CAMPAIGN',
      '<input id="new-name" class="search" placeholder="CAMPAIGN NAME" style="margin-bottom:0">'
      + '<button class="btn primary" data-act="create">CREATE</button>'
      + '<button class="btn" data-act="create" data-example="1">CREATE WITH THE EXAMPLE STORY</button>')
    + '</div></div>';
  if (state.drawn.lobby !== html || !document.getElementById('new-name')) {
    const kept = keepTyping(app);
    state.drawn = { lobby: html };
    app.innerHTML = html;
    restoreTyping(app, kept);
  }
}

/**
 * Description: Draws the story map: one tab for each stage, the chosen stage as a diagram with
 * the current node inverted, and that stage's nodes as a list. The map shows the stage the
 * table is in until the Keeper picks another tab.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderMap() {
  const story = state.snap.story;
  if (!story) {
    return win('STORY.MAP', '<div>No story yet.</div><button class="btn primary" data-act="editor">PASTE A STORY FILE</button>');
  }
  const groups = mapGroups(story);
  if (!groups.length) return win('STORY.MAP', '<div class="sub">The story has no nodes yet.</div>');
  const current = state.snap.campaign.currentNodeId;
  const here = story.nodes.find(node => node.id === current);
  const home = groups.find(group => group.nodes.includes(here)) || groups[0];
  const shown = groups.find(group => group.id === state.mapStage) || home;
  const plan = layoutStage(shown.nodes);
  const map = plan ? drawStageMap(story, groups, shown, plan) : drawRowMap(story, shown.nodes);

  const tabs = groups.length < 2 ? '' : groups.map(group =>
    `<button class="${group === shown ? 'on' : ''}" data-act="stage" data-stage="${esc(group.id)}" title="${esc(group.title)}">`
    + `${esc(group.label)} · ${group.nodes.length}${group === shown ? ' NODES' : ''}</button>`).join('');
  const at = here
    ? `<span class="at">YOU ARE AT <b class="inv">${esc(here.title.toUpperCase())}</b>${shown === home ? '' : ' IN ' + esc(home.label)}</span>`
    : '';
  const list = shown.nodes.map(node =>
    `<button data-act="go" data-node="${esc(node.id)}" class="${node.id === current ? 'on' : ''}">${esc(node.title)}${node.isEnding ? ' · ENDING' : ''}</button>`).join('');
  return win('STORY.MAP · ' + esc(story.title.toUpperCase()),
    `<div class="stagetabs">${tabs}${at}</div><div class="map" data-x="${map.x}">${map.svg}</div>`
    + `<div class="small" style="margin:6px 0">${map.hint}</div>`
    + `<div class="sec">${esc(shown.title.toUpperCase())}</div><div class="nodelist scroll">${list}</div>`);
}

/**
 * Description: Splits the story's nodes into the groups the map has a tab for. Each stage is a
 * group, and nodes under no stage make one more. A story in which no stage is large enough to
 * be drawn around a hub stays one group, so that a small story is drawn whole.
 * Inputs:
 * - story: the compiled story graph.
 * Outputs: the groups in story order, each with its id, its tab label, its title and its nodes
 * in file order. A story without nodes gives no groups.
 */
function mapGroups(story) {
  const groups = (story.stages || [])
    .map((stage, index) => ({
      id: stage.id,
      label: `STAGE ${index + 1}`,
      title: stage.title,
      nodes: story.nodes.filter(node => node.stageId === stage.id),
    }))
    .filter(group => group.nodes.length);
  if (!groups.some(group => layoutStage(group.nodes))) {
    return story.nodes.length ? [{ id: '', label: 'STORY', title: 'Every node', nodes: story.nodes }] : [];
  }
  const loose = story.nodes.filter(node => !groups.some(group => group.id === node.stageId));
  if (loose.length) groups.unshift({ id: '', label: 'NO STAGE', title: 'Nodes under no stage', nodes: loose });
  return groups;
}

/**
 * Description: Places the nodes of one stage around its hub, the node that the most other
 * nodes of the stage lead to. The nodes before the hub sit in rows above it. The nodes after
 * it sit in columns under it, and a new column starts at each node the hub leads to.
 * Inputs:
 * - nodes: the stage's nodes in file order.
 * Outputs: the drawing's width, each node's box by node id, the hub, the node after the hub
 * that the most nodes lead to (or null), the height of the line that joins the hub to its
 * columns, a function that gives the box at a column and row, and how many rows each column
 * holds. The output is null when the stage is small, has no hub, or would make one column.
 * Constraints: at most STAGE_COLUMNS columns are made. The shortest neighbouring pair of
 * columns is joined until that holds.
 */
function layoutStage(nodes) {
  if (nodes.length < HUB_STAGE_SIZE) return null;
  const inside = new Set(nodes.map(node => node.id));
  const arriving = {};
  for (const node of nodes) {
    for (const link of nodeLinks(node)) {
      if (inside.has(link.to) && link.to !== node.id) arriving[link.to] = (arriving[link.to] || 0) + 1;
    }
  }
  const busiest = list => list.reduce(
    (best, node) => ((arriving[node.id] || 0) > (best ? arriving[best.id] : HUB_LINKS - 1) ? node : best), null);
  const hub = busiest(nodes);
  if (!hub) return null;

  const before = nodes.slice(0, nodes.indexOf(hub));
  const after = nodes.slice(nodes.indexOf(hub) + 1);
  const heads = nodeLinks(hub).map(link => after.findIndex(node => node.id === link.to)).filter(index => index > 0);
  const starts = Array.from(new Set([0].concat(heads))).sort((a, b) => a - b);
  const columns = starts.map((start, index) => after.slice(start, starts[index + 1]));
  if (columns.length < 2) return null;
  while (columns.length > STAGE_COLUMNS) {
    let at = 0;
    for (let index = 1; index < columns.length - 1; index++) {
      if (columns[index].length + columns[index + 1].length < columns[at].length + columns[at + 1].length) at = index;
    }
    columns.splice(at, 2, columns[at].concat(columns[at + 1]));
  }

  const width = 2 * BOX.margin + STAGE_COLUMNS * BOX.w + (STAGE_COLUMNS - 1) * BOX.gapX;
  const centre = (index, count) => width / 2 + (index - (count - 1) / 2) * (BOX.w + BOX.gapX);
  const box = (kind, cx, y, more) => Object.assign({ kind, x: cx - BOX.w / 2, y, w: BOX.w, h: BOX.h, cx, cy: y + BOX.h / 2 }, more);
  const spots = {};
  const lines = Math.ceil(before.length / STAGE_COLUMNS);
  before.forEach((node, index) => {
    const line = Math.floor(index / STAGE_COLUMNS);
    const count = Math.min(STAGE_COLUMNS, before.length - line * STAGE_COLUMNS);
    spots[node.id] = box('open', centre(index % STAGE_COLUMNS, count), BOX.openTop + line * BOX.openPitchY, { line, index });
  });
  const hubY = lines ? BOX.openTop + lines * BOX.openPitchY + 26 : BOX.openTop;
  spots[hub.id] = { kind: 'hub', x: (width - BOX.hubW) / 2, y: hubY, w: BOX.hubW, h: BOX.hubH, cx: width / 2, cy: hubY + BOX.hubH / 2 };
  const busY = hubY + BOX.hubH + 28;
  const place = (col, row) => box('col', centre(col, columns.length), busY + 24 + row * BOX.pitchY, { col, row });
  columns.forEach((column, col) => column.forEach((node, row) => { spots[node.id] = place(col, row); }));
  return { width, spots, hub, wayOn: busiest(after), busY, place, tails: columns.map(column => column.length) };
}

/**
 * Description: Draws one stage as a diagram around its hub. A bright line joins a node to the
 * next scene. A faint arrow is any other link. A link back to the hub is a filled corner on the
 * box, and a link to the stage's second most linked node is a hollow corner, so that those
 * lines do not cover the map. A link that leaves the stage ends at a dashed box that opens the
 * other stage's map.
 * Inputs:
 * - story: the compiled story graph.
 * - groups: every group the map has a tab for.
 * - group: the group to draw.
 * - plan: the group's layout, from layoutStage.
 * Outputs: the SVG, the line of explanation under it, and the x of the current node in the
 * drawing's units, or of the middle when the current node is in another stage.
 */
function drawStageMap(story, groups, group, plan) {
  const { spots, hub, wayOn, busY, place } = plan;
  const current = state.snap.campaign.currentNodeId;
  const now = story.nodes.find(node => node.id === current);
  const open = new Set(now ? nodeLinks(now).map(link => link.to) : []);
  const tails = plan.tails.slice();
  const hubSpot = spots[hub.id];
  const back = new Set();
  const onward = new Set();
  const ways = {};
  const lanes = {};
  const lane = key => {
    lanes[key] = (lanes[key] || 0) + 1;
    return 4 + 4 * ((lanes[key] - 1) % 4);
  };
  const line = (d, colour, link, arrow) => `<path d="${d}" fill="none" stroke="${colour}"`
    + `${link.roll ? ' stroke-dasharray="4 3"' : ''}${arrow ? ' marker-end="url(#arrow-faint)"' : ''}/>`;
  let faint = '';
  let bright = '';
  let bus = `M${hubSpot.cx} ${hubSpot.y + hubSpot.h}V${busY}`;
  let busLeft = hubSpot.cx;
  let busRight = hubSpot.cx;

  for (const node of group.nodes) {
    const from = spots[node.id];
    const bottom = from.y + from.h;
    for (const link of nodeLinks(node)) {
      const to = spots[link.to];
      if (link.to === node.id) continue;
      if (!to) {
        const target = groups.find(other => other.nodes.some(item => item.id === link.to));
        if (!target) continue;
        const col = from.kind === 'col' ? from.col : tails.length - 1;
        const key = `${col}/${target.id}`;
        if (!ways[key]) ways[key] = Object.assign(place(col, tails[col]++), { group: target });
        const way = ways[key];
        if (from.kind !== 'col') {
          faint += line(arrowTo(from, way), FAINT, link, true);
        } else if (way.row === from.row + 1) {
          bright += line(`M${from.cx} ${bottom}V${way.y}`, PAPER, link);
        } else {
          const out = from.x + from.w + lane(`${col}/1`);
          bright += line(`M${from.x + from.w} ${from.cy}H${out}V${way.cy}H${way.x + way.w}`, PAPER, link);
        }
      } else if (from.kind === 'hub') {
        if (to.kind !== 'col') {
          faint += line(arrowTo(from, to), FAINT, link, true);
          continue;
        }
        const x = to.row === 0 ? to.cx : to.x - lane(`${to.col}/-1`);
        bus += to.row === 0 ? `M${x} ${busY}V${to.y}` : `M${x} ${busY}V${to.cy}H${to.x}`;
        busLeft = Math.min(busLeft, x);
        busRight = Math.max(busRight, x);
      } else if (to.kind === 'hub') {
        if (from.kind === 'col') back.add(node.id);
        else if (from.cx > to.x + to.w) bright += line(`M${from.cx} ${bottom}V${to.cy}H${to.x + to.w}`, PAPER, link);
        else if (from.cx < to.x) bright += line(`M${from.cx} ${bottom}V${to.cy}H${to.x}`, PAPER, link);
        else bright += line(`M${from.cx} ${bottom}V${to.y}`, PAPER, link);
      } else if (from.kind === 'open' && to.kind === 'open' && to.index === from.index + 1) {
        const across = `M${from.x + from.w} ${from.cy}H${to.x}`;
        const wrapped = `M${from.cx} ${bottom}V${bottom + 9}H${to.cx}V${to.y}`;
        bright += line(to.line === from.line ? across : wrapped, PAPER, link);
      } else if (from.kind === 'open' && to.kind === 'open' && to.line === from.line) {
        const over = from.y - lane(`open/${from.line}`);
        faint += line(`M${from.cx} ${from.y}V${over}H${to.cx}V${to.y - 2}`, FAINT, link, true);
      } else if (from.kind === 'col' && to.kind === 'col' && to.col === from.col && to.row === from.row + 1) {
        bright += line(`M${from.cx} ${bottom}V${to.y}`, PAPER, link);
      } else if (wayOn && link.to === wayOn.id) {
        onward.add(node.id);
      } else if (from.kind === 'col' && to.kind === 'col' && to.col === from.col) {
        const side = to.row > from.row ? 1 : -1;
        const edge = side > 0 ? from.x + from.w : from.x;
        const out = edge + side * lane(`${from.col}/${side}`);
        faint += line(`M${edge} ${from.cy}H${out}V${to.cy}H${edge + side * 2}`, FAINT, link, true);
      } else {
        faint += line(arrowTo(from, to), FAINT, link, true);
      }
    }
  }
  bus += `M${busLeft} ${busY}H${busRight}`;

  let boxes = '';
  for (const node of group.nodes) {
    boxes += mapBox(node, spots[node.id], {
      now: node.id === current,
      open: open.has(node.id),
      outer: node.isEnding || node.id === story.startNodeId,
      back: back.has(node.id),
      onward: onward.has(node.id),
    });
  }
  for (const way of Object.values(ways)) {
    boxes += `<g class="node" data-act="stage" data-stage="${esc(way.group.id)}"><title>${esc(way.group.title)}</title>`
      + `<rect x="${way.x}" y="${way.y}" width="${way.w}" height="${way.h}" fill="${INK}" stroke="${PAPER}" stroke-dasharray="4 3"/>`
      + `<text x="${way.cx}" y="${way.cy + 4}" text-anchor="middle">TO ${esc(way.group.label)}</text></g>`;
  }

  const height = busY + 24 + Math.max(...tails) * BOX.pitchY - (BOX.pitchY - BOX.h) + 12;
  const svg = `<svg viewBox="0 0 ${plan.width} ${height}" style="min-width:${Math.round(plan.width * 0.85)}px" xmlns="http://www.w3.org/2000/svg">`
    + `<defs><marker id="arrow-faint" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0 L8 4 L0 8 z" fill="${FAINT}"/></marker></defs>`
    + faint + bright
    + `<path d="${bus}" fill="none" stroke="${PAPER}" stroke-width="${current === hub.id ? 2 : 1}"/>`
    + boxes + '</svg>';
  const hint = 'A bright line leads on to the next scene. A faint arrow is another link, and a dashed line is a roll result. '
    + `<i class="mk"></i> can go back to ${esc(hub.title)}. `
    + (wayOn ? `<i class="mk hollow"></i> can go on to ${esc(wayOn.title)}. ` : '')
    + 'A thick outline can be reached from the current node. A dashed box opens another stage. Click a node to move the table there.';
  return { svg, hint, x: spots[current] ? spots[current].cx : plan.width / 2 };
}

/**
 * Description: Draws one node of a stage's map: its box, its name and its corner marks.
 * Inputs:
 * - node: the node.
 * - spot: the node's box, from layoutStage.
 * - look: whether the node is the current one (now), can be reached from the current one
 *   (open), is the story's start or an ending (outer), leads back to the hub (back), and leads
 *   to the stage's second most linked node (onward).
 * Outputs: the SVG for the node. Clicking it moves the table there.
 */
function mapBox(node, spot, look) {
  const ground = look.now ? PAPER : INK;
  const mark = look.now ? INK : PAPER;
  const letters = spot.kind === 'hub' ? 18 : 15;
  const label = node.title.length > letters ? node.title.slice(0, letters - 1) + '…' : node.title;
  return `<g class="node ${look.now ? 'now' : ''}" data-act="go" data-node="${esc(node.id)}"><title>${esc(node.title)}</title>`
    + (look.outer ? `<rect x="${spot.x - 3}" y="${spot.y - 3}" width="${spot.w + 6}" height="${spot.h + 6}" fill="${INK}" stroke="${PAPER}"/>` : '')
    + `<rect x="${spot.x}" y="${spot.y}" width="${spot.w}" height="${spot.h}" fill="${ground}" stroke="${PAPER}" stroke-width="${look.open ? 2 : 1}"/>`
    + `<text x="${spot.cx}" y="${spot.cy + 4}" text-anchor="middle"${spot.kind === 'hub' ? ' style="font-size:13px"' : ''}>${esc(label)}</text>`
    + (look.back ? `<rect x="${spot.x}" y="${spot.y}" width="7" height="7" fill="${mark}"/>` : '')
    + (look.onward ? `<rect x="${spot.x + spot.w - 6.5}" y="${spot.y + 0.5}" width="6" height="6" fill="${ground}" stroke="${mark}"/>` : '')
    + '</g>';
}

/**
 * Description: Makes a straight line from the middle of one box to the edge of another, so
 * that an arrow head at its end is not hidden under the second box.
 * Inputs:
 * - from, to: the two boxes, each with its middle (cx, cy) and its size (w, h).
 * Outputs: the path text.
 * Constraints: the two boxes must not share a middle.
 */
function arrowTo(from, to) {
  const dx = to.cx - from.cx;
  const dy = to.cy - from.cy;
  const reach = Math.min(
    dx ? (to.w / 2 + 2) / Math.abs(dx) : Infinity,
    dy ? (to.h / 2 + 2) / Math.abs(dy) : Infinity);
  return `M${from.cx} ${from.cy}L${Math.round(to.cx - dx * reach)} ${Math.round(to.cy - dy * reach)}`;
}

/**
 * Description: Draws a group of nodes in rows by their distance from the first node. This is
 * the map of a story or stage that has no hub. A group with many nodes in one row gets a
 * diagram wider than the window.
 * Inputs:
 * - story: the compiled story graph.
 * - nodes: the nodes to draw, in file order.
 * Outputs: the SVG, the line of explanation under it, and the x of the current node in the
 * drawing's units, or 0 when the current node is not among the nodes.
 */
function drawRowMap(story, nodes) {
  const current = state.snap.campaign.currentNodeId;
  const start = nodes.some(node => node.id === story.startNodeId) ? story.startNodeId : nodes[0].id;
  const layout = layoutMap(nodes, start);
  const boxWidth = layout.boxWidth;
  let backLines = '';
  let lines = '';
  let boxes = '';

  for (const edge of layout.edges) {
    const from = layout.at[edge.from];
    const to = layout.at[edge.to];
    let x1 = from.x, y1 = from.y, x2 = to.x, y2 = to.y;
    if (to.y === from.y) {
      const right = to.x > from.x;
      x1 += (right ? 1 : -1) * boxWidth / 2;
      x2 -= (right ? 1 : -1) * (boxWidth / 2 + 4);
      y1 += right ? -5 : 5;
      y2 = y1;
    } else {
      const down = to.y > from.y;
      y1 += down ? 15 : -15;
      y2 += down ? -19 : 19;
    }
    const back = to.y < from.y;
    const line = `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${back ? '#3a3a3c' : PAPER}" stroke-width="1" ${edge.roll ? 'stroke-dasharray="4 3"' : ''} marker-end="url(#${back ? 'arrow-back' : 'arrow'})"/>`;
    if (back) backLines += line; else lines += line;
  }
  for (const node of nodes) {
    const place = layout.at[node.id];
    const now = node.id === current;
    const outer = node.isEnding || node.id === story.startNodeId;
    const x = place.x - boxWidth / 2;
    const y = place.y - 15;
    const letters = Math.max(6, Math.floor(boxWidth / 6.6));
    const label = node.title.length > letters ? node.title.slice(0, letters - 1) + '…' : node.title;
    boxes += `<g class="node ${now ? 'now' : ''}" data-act="go" data-node="${esc(node.id)}"><title>${esc(node.title)}</title>`
      + (outer ? `<rect x="${x - 3}" y="${y - 3}" width="${boxWidth + 6}" height="36" fill="${INK}" stroke="${PAPER}"/>` : '')
      + `<rect x="${x}" y="${y}" width="${boxWidth}" height="30" fill="${now ? PAPER : INK}" stroke="${PAPER}"/>`
      + `<text x="${place.x}" y="${place.y + 4}" text-anchor="middle">${esc(label)}</text></g>`;
  }
  const wide = layout.width > MAP_WIDTH;
  const marker = (id, colour) => `<marker id="${id}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0 L8 4 L0 8 z" fill="${colour}"/></marker>`;
  const svg = `<svg viewBox="0 0 ${layout.width} ${layout.height}" ${wide ? `style="width:${layout.width}px"` : ''} xmlns="http://www.w3.org/2000/svg">`
    + `<defs>${marker('arrow', PAPER)}${marker('arrow-back', '#3a3a3c')}</defs>`
    + backLines + lines + boxes + '</svg>';
  const hint = 'A solid line is an action. A dashed line is a roll result. A faint line leads back to an earlier node. Click a node to move the table there.'
    + (wide ? ' The map is wider than this window, so it scrolls sideways.' : '');
  return { svg, hint, x: layout.at[current] ? layout.at[current].x : 0 };
}

/**
 * Description: Places a group of nodes in rows by their distance from a starting node.
 * Inputs:
 * - nodes: the nodes to place.
 * - startId: the id of the node that the distances are counted from.
 * Outputs: the canvas size, the box width, each node's centre, and the edges to draw. Only the
 * links between two different nodes of the group are edges.
 */
function layoutMap(nodes, startId) {
  const inside = new Set(nodes.map(node => node.id));
  const edges = [];
  for (const node of nodes) {
    for (const link of nodeLinks(node)) {
      if (inside.has(link.to) && link.to !== node.id) edges.push({ from: node.id, to: link.to, roll: link.roll });
    }
  }
  const depth = { [startId]: 0 };
  const queue = [startId];
  while (queue.length) {
    const id = queue.shift();
    for (const edge of edges) {
      if (edge.from === id && depth[edge.to] === undefined) {
        depth[edge.to] = depth[id] + 1;
        queue.push(edge.to);
      }
    }
  }
  const deepest = Math.max(0, ...Object.values(depth));
  const rows = [];
  for (const node of nodes) {
    const row = depth[node.id] === undefined ? deepest + 1 : depth[node.id];
    (rows[row] = rows[row] || []).push(node.id);
  }
  const widest = Math.max(1, ...rows.filter(Boolean).map(row => row.length));
  const width = Math.max(MAP_WIDTH, widest * MAP_BOX_ROOM);
  const boxWidth = Math.min(132, Math.floor(width / widest) - 14);
  const at = {};
  rows.forEach((row, index) => {
    if (!row) return;
    row.forEach((id, position) => {
      at[id] = { x: Math.round((position + 0.5) * width / row.length), y: 26 + index * 62 };
    });
  });
  return { width, height: 52 + (rows.length - 1) * 62, boxWidth, at, edges };
}

/**
 * Description: Lists the nodes a node leads to, by its actions and by its roll results.
 * Inputs:
 * - node: a node of the story.
 * Outputs: one entry for each node it leads to, in the order written, with the target's id
 * and whether the link is a roll result only.
 */
function nodeLinks(node) {
  const links = [];
  const add = (to, roll) => {
    if (to && !links.some(link => link.to === to)) links.push({ to, roll });
  };
  for (const exit of node.exits) add(exit.target, false);
  for (const roll of node.rolls) {
    for (const result of roll.results) add(result.target, true);
  }
  return links;
}

/**
 * Description: Lays out Keeper notes as paragraphs, with a line that starts with ### drawn as
 * a small heading.
 * Inputs:
 * - notes: the notes as the story file has them, one paragraph to a line.
 * Outputs: the HTML.
 */
function notesHtml(notes) {
  return notes.split('\n').filter(line => line.trim()).map(line => {
    const heading = line.match(/^#{3,}\s+(.*)$/);
    return heading ? `<p class="kn head">${esc(heading[1])}</p>` : `<p class="kn">${esc(line)}</p>`;
  }).join('');
}

/**
 * Description: Scrolls a wide story diagram sideways so that the current node is in the
 * middle of its window.
 * Inputs: none.
 * Outputs: none.
 */
function centreMap() {
  const map = document.querySelector('.map');
  const svg = map && map.querySelector('svg');
  if (!svg || svg.clientWidth <= map.clientWidth) return;
  const scale = svg.clientWidth / svg.viewBox.baseVal.width;
  map.scrollLeft = Number(map.dataset.x) * scale - map.clientWidth / 2;
}

/**
 * Description: Draws the current node: read-aloud text, exits, notes, checks and rolls. The exits
 * come before the notes so that they stay on the first screen.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderNode() {
  const story = state.snap.story;
  const node = story && story.nodes.find(item => item.id === state.snap.campaign.currentNodeId);
  if (!node) return win('NODE', '<div class="sub">The story has no current node. Import a story file first.</div>');
  const title = id => { const found = story.nodes.find(item => item.id === id); return found ? found.title : id; };

  let html = `<h3>${esc(node.title)}</h3>`;
  if (node.id === story.startNodeId) html += '<span class="pill">START</span>';
  if (node.isEnding) html += '<span class="pill">ENDING</span>';
  const stage = (story.stages || []).find(item => item.id === node.stageId);
  if (stage) html += `<span class="pill">${esc(stage.title.toUpperCase())}</span>`;

  html += sceneHtml();
  if (node.readAloud.length) html += '<div class="sec" style="margin-top:10px">READ ALOUD</div>';
  node.readAloud.forEach((text, index) => {
    html += `<div class="ra pre" draggable="true" data-drag="text">${esc(text)}</div><button data-act="send" data-index="${index}">SEND TO THE PLAYERS' PHONES</button> ${oneButton('text', text)}`;
  });
  if (node.exits.length) html += '<div class="sec">WHAT THE INVESTIGATORS CAN DO</div>';
  for (const exit of node.exits) {
    html += `<button class="exit" data-act="go" data-node="${esc(exit.target)}"${exitData(node, exit)}>${esc(exit.label)}<small>leads to ${esc(title(exit.target))}${exitCost(exit)}${exit.remark ? ' · ' + esc(exit.remark) : ''}</small></button>`;
  }
  if (node.keeperNotes) html += `<div class="sec">KEEPER NOTES</div>${notesHtml(node.keeperNotes)}`;
  for (const check of node.sanityChecks) {
    html += `<div class="rollbox"><b>SANITY CHECK ${esc(check.pass)}/${esc(check.fail)}</b><div class="sub">Lose ${esc(check.pass)} on a pass and ${esc(check.fail)} on a fail. Players tap SANITY ROLL on their Sheet tab. Apply the loss in TABLE.DAT.</div></div>`;
  }
  for (const roll of node.rolls) {
    html += `<div class="rollbox"><b>ROLL ${esc(roll.subject.toUpperCase())}${roll.difficulty === 'regular' ? '' : ' (' + roll.difficulty.toUpperCase() + ')'}</b>`
      + (roll.remark ? `<div class="sub">${esc(roll.remark)}</div>` : '');
    for (const result of roll.results) {
      html += result.target
        ? `<button class="exit" data-act="go" data-node="${esc(result.target)}">${result.level.toUpperCase()}: ${esc(result.text)}<small>leads to ${esc(title(result.target))}</small></button>`
        : `<div class="sub" style="margin-top:5px">${result.level.toUpperCase()}: ${esc(result.text)}</div>`;
    }
    html += '</div>';
  }

  const from = story.nodes.filter(other => other.id !== node.id && (
    other.exits.some(exit => exit.target === node.id)
    || other.rolls.some(roll => roll.results.some(result => result.target === node.id))));
  if (from.length) {
    html += '<div class="sec">CAME FROM</div><div class="row" style="flex-wrap:wrap">'
      + from.map(other => `<button class="quiet" data-act="go" data-node="${esc(other.id)}">${esc(other.title)}</button>`).join('') + '</div>';
  }
  return win('NODE · ' + esc(node.title.toUpperCase()), html);
}

/**
 * Description: Draws the SET THE SCENE button, the AUTO switch, and a line that says what the
 * button will do for the current node. A part that is missing stands in a dashed box.
 * Inputs: none.
 * Outputs: the HTML, for the top of the NODE window.
 */
function sceneHtml() {
  const plan = scenePlan();
  const usable = plan.some(part => part.status !== 'missing');
  const line = plan.map(part => part.status === 'missing'
    ? `<span class="miss">${esc(part.says)}</span>`
    : `<span>${esc(part.says)}</span>`).join(' ');
  const hint = 'When AUTO is on, moving the table to a node sets that node\'s scene without a click.';
  return `<div class="row scene"><button class="primary grow" data-act="scene" ${usable ? '' : 'disabled'}>SET THE SCENE</button>`
    + `<button class="${state.autoScene ? 'on' : ''}" data-act="autoscene" aria-pressed="${state.autoScene}" title="${esc(hint)}">AUTO ${state.autoScene ? 'ON' : 'OFF'}</button></div>`
    + `<div class="sub sceneplan">${line}</div>`;
}

/**
 * Description: Works out what setting the scene would do for the current node, from the music,
 * the ambience and the location the server chose for it.
 * Inputs: none.
 * Outputs: one entry each for the music, the ambience and the location, with:
 * - kind, slug, name: the slot, with an empty slug and name when the story names none.
 * - status: ready, already when it is playing or shown now, or missing.
 * - why: what is missing, or an empty string.
 * - says: a sentence for the line under the button.
 * - pictureId: the location's picture slot, when there is one.
 */
function scenePlan() {
  const scene = state.snap.scene || {};
  const shown = state.snap.campaign.shown;
  return ['music', 'ambience', 'location'].map(kind => {
    const named = scene[kind];
    if (!named) return { kind, slug: '', name: '', status: 'missing', why: 'none named', says: `No ${kind} is named.` };
    const part = { kind, slug: named.slug, name: named.name };
    const label = `${kind} ${named.name}`;
    const found = (kind === 'location' ? state.snap.pictures : state.snap.sounds)
      .find(slot => slot.kind === kind && slot.slug === named.slug);
    const filled = found && (kind === 'location' ? found.filled : isWebLink(found.url));
    if (!filled) {
      const why = kind === 'location' ? 'no picture yet' : 'no link yet';
      return { ...part, status: 'missing', why, says: `The ${label} has ${why}.` };
    }
    const already = kind === 'location'
      ? Boolean(shown && shown.kind === 'picture' && shown.pictureId === found.id)
      : isPlaying(found);
    const does = kind === 'location' ? 'Shows' : 'Plays';
    const done = kind === 'location' ? 'on the phones' : 'playing';
    return {
      ...part,
      status: already ? 'already' : 'ready',
      why: '',
      says: already ? `The ${label} is already ${done}.` : `${does} the ${label}.`,
      pictureId: kind === 'location' ? found.id : null,
    };
  });
}

/**
 * Description: Sets the current node's scene: plays its music and its ambience, and shows its
 * location picture on every phone. The taskbar then says what was set and what was skipped.
 * Inputs: none.
 * Outputs: none.
 * Constraints: a cue that is already playing is not started again, and a picture that is
 * already on the phones is not sent again. A part that is missing leaves its channel, or the
 * phones, as they are.
 */
async function setScene() {
  const base = `/table/campaigns/${state.campaignId}`;
  const set = [], kept = [], skipped = [];
  for (const part of scenePlan()) {
    const label = part.name ? `${part.kind} ${part.name}` : part.kind;
    if (part.status === 'missing') {
      skipped.push(`${label} (${part.why})`);
    } else if (part.status === 'already') {
      kept.push(label);
      if (part.kind !== 'location') resumeChannel(state.channels[part.kind]);
    } else if (part.kind !== 'location') {
      playCue(`${part.kind}/${part.slug}`);
      set.push(label);
    } else {
      try {
        await api('POST', `${base}/show`, { kind: 'picture', pictureId: part.pictureId });
        set.push(label);
      } catch (error) {
        skipped.push(`${label} (${error.message})`);
      }
    }
  }
  state.message = [
    set.length ? `Scene set: ${set.join(', ')}.` : 'Nothing new to set.',
    kept.length ? `Already on: ${kept.join(', ')}.` : '',
    skipped.length ? `Skipped: ${skipped.join(', ')}.` : '',
  ].filter(Boolean).join(' ');
}

/**
 * Description: Sets the scene when the AUTO switch is on and the table has moved to another
 * node since the last reply, whichever way it was moved.
 * Inputs: none.
 * Outputs: none.
 * Constraints: opening a campaign is not a move, so nothing plays by itself then.
 */
async function followScene() {
  if (!state.campaignId || !state.snap) return;
  const before = state.sceneNode;
  const now = state.snap.campaign.currentNodeId;
  state.sceneNode = now;
  if (!state.autoScene || !before || !now || before === now) return;
  await setScene();
  render();
  poll();
}

/**
 * Description: Draws what the current stage is like to each of the five senses, for the Keeper
 * to describe aloud. A sense line that belongs to the current node alone is marked HERE. A
 * sense with nothing written shows as an empty placeholder.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderSenses() {
  const { story, node, stage } = currentPlace();
  if (!node) return win('SENSES', '<div class="sub">The story has no current node. Import a story file first.</div>');
  const stages = story.stages || [];
  const here = node.senses || [];
  if (!stage && !here.length) {
    const why = stages.length
      ? 'This node is not under a stage, and it has no sense lines of its own.'
      : 'This story has no stages yet. In the story file, a stage starts with a line like "# Stage 1: The Yard". Under it come lines like "- Smell: Diesel and cut grass."';
    return win('SENSES', `<div class="sub">${esc(why)}</div>`);
  }

  let html = '';
  if (stage) {
    html += `<h3>${esc(stage.title)}</h3><span class="pill">STAGE ${stages.indexOf(stage) + 1} OF ${stages.length}</span>`;
    if (stage.notes) html += `<div class="pre" style="margin-top:8px">${esc(stage.notes)}</div>`;
  }
  html += '<div class="senses">';
  const row = (line, mark) => `<p draggable="true" data-drag="text" data-text="${esc(line.text)}">${mark}${esc(line.text)} ${oneButton('text', line.text)}</p>`;
  for (const [sense, label] of SENSE_ROWS) {
    const whole = (stage ? stage.senses : []).filter(line => line.sense === sense).map(line => row(line, ''));
    const local = here.filter(line => line.sense === sense).map(line => row(line, '<span class="inv">HERE</span> '));
    const lines = whole.concat(local);
    html += lines.length
      ? `<div class="sense"><b>${label}</b><div>${lines.join('')}</div></div>`
      : `<div class="sense empty"><b>${label}</b><div class="dither blank"><span>NOT WRITTEN YET</span></div></div>`;
  }
  html += '</div>';
  return win('SENSES · ' + esc((stage ? stage.title : node.title).toUpperCase()), html);
}

/**
 * Description: Draws one row for each investigator, with buttons that change the four
 * numbers.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderTable() {
  const stat = (investigator, field, label, max) =>
    `<div class="stat"><small>${label}</small><b>${investigator[field]}</b>${max === null ? '' : `<i>/${max}</i>`}`
    + `<div class="pm"><button data-act="adjust" data-id="${investigator.id}" data-field="${field}" data-sign="-1">−</button>`
    + `<button data-act="adjust" data-id="${investigator.id}" data-field="${field}" data-sign="1">+</button></div></div>`;
  const rows = state.snap.investigators.map(investigator =>
    `<div class="who ${investigator.online ? '' : 'off'}" data-who="${investigator.id}"><div class="l1"><i class="dot ${investigator.online ? 'on' : ''}"></i><b>${esc(investigator.name)}</b><span class="sub">${esc(investigator.career || '')} · ${investigator.online ? 'connected' : 'away'}</span></div>`
    + `<div class="stats">${stat(investigator, 'hp', 'HP', investigator.hpMax)}${stat(investigator, 'sanity', 'SAN', 99)}${stat(investigator, 'luck', 'LUCK', null)}${stat(investigator, 'mp', 'MP', investigator.mpMax)}</div></div>`).join('');
  const steps = [1, 5, 10].map(step => `<button data-act="step" data-step="${step}" class="${state.step === step ? 'primary' : ''}">${step}</button>`).join('');
  return win('TABLE.DAT', `<div class="row"><span class="small grow">EACH − OR + CHANGES BY</span>${steps}</div>`
    + (rows || '<div class="sub" style="margin-top:8px">Nobody has joined yet. Players open the address in the menu bar and type the join code.</div>'));
}

/**
 * Description: Draws the picture slots, grouped by whether the current node or its stage
 * names them.
 * Inputs: none.
 * Outputs: the window's HTML.
 * Constraints: a slot's picture is loaded only when the slot is scrolled near, so that a
 * campaign with many large pictures opens quickly.
 */
function renderPictures() {
  const current = state.snap.campaign.currentNodeId;
  const stageNodes = (currentPlace().stage || { nodeIds: [] }).nodeIds;
  const here = [], nearby = [], party = [], story = [], elsewhere = [];
  const seated = state.snap.investigators.map(investigator => slug(investigator.name));
  for (const picture of state.snap.pictures) {
    if (picture.nodeIds.includes(current)) here.push(picture);
    else if (picture.nodeIds.some(id => stageNodes.includes(id))) nearby.push(picture);
    else if (picture.kind === 'character' && seated.includes(picture.slug)) party.push(picture);
    else if (picture.nodeIds.length === 0) story.push(picture);
    else elsewhere.push(picture);
  }
  const card = picture => {
    const key = `${picture.kind}/${picture.slug}`;
    const inside = picture.filled
      ? `<img loading="lazy" decoding="async" draggable="false" src="/table/pictures/${picture.id}/file?v=${state.bust[key] || 0}" alt="${esc(picture.name)}">`
      : `<span>${picture.kind.toUpperCase()}</span>`;
    const carry = picture.filled ? `draggable="true" data-drag="slot" data-id="${picture.id}"` : '';
    return `<div class="slot ${state.armed === key ? 'armed' : ''}" data-act="arm" data-slot="${esc(key)}" ${carry} title="${esc(picture.note)}">`
      + `<div class="ph ${picture.filled ? '' : 'dither'}">${inside}</div><b>${esc(picture.name)}</b><div class="sub">${esc(picture.note || picture.kind)}</div>`
      + `<div class="row"><button data-act="choose" data-slot="${esc(key)}">FILE</button>`
      + (picture.filled ? `<button data-act="showpic" data-id="${picture.id}">SHOW</button><button class="quiet" data-act="clearpic" data-slot="${esc(key)}">${state.sure === key ? 'SURE?' : 'CLEAR'}</button>` : '')
      + `</div>${picture.filled ? oneButton('picture', picture.id) : ''}</div>`;
  };
  const section = (label, list) => list.length ? `<div class="sec">${label}</div><div class="slots">${list.map(card).join('')}</div>` : '';
  const armed = state.armed && !state.armed.startsWith('note/')
    ? `Slot ${state.armed} is selected. Press Ctrl+V to paste a picture into it.`
    : 'Click a slot, then press Ctrl+V to paste a picture into it. You can also drop a file on a slot. '
      + 'Drag a filled slot onto the phones window to show it, or onto another slot to copy it.';
  return win('PICTURES · CHARACTERS, LOCATIONS, ITEMS',
    `<div class="small" style="margin-bottom:8px">${esc(armed)}</div>`
    + section('IN THIS NODE', here) + section('ELSEWHERE IN THIS STAGE', nearby)
    + section('INVESTIGATORS · SHOWN ON THEIR OWN PHONE', party)
    + section('WHOLE STORY', story) + section('ELSEWHERE IN THE STORY', elsewhere)
    + (state.snap.pictures.length ? '' : '<div class="sub">No slots yet. A story file makes one for each character, location and item it names.</div>')
    + '<div class="sec">ADD A SLOT</div><div class="row"><select id="pic-kind"><option value="character">character</option><option value="location">location</option><option value="item">item</option></select>'
    + '<input id="pic-name" class="grow" placeholder="NAME"><button data-act="addpic">CHOOSE A FILE</button></div>');
}

/**
 * Description: Draws the music, ambience and effect slots, each with its link field. In each
 * group the slots the current node names come first, then those of its stage.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderSounds() {
  const current = state.snap.campaign.currentNodeId;
  const stageNodes = (currentPlace().stage || { nodeIds: [] }).nodeIds;
  const cue = sound => {
    const key = `${sound.kind}/${sound.slug}`;
    let here = '';
    if (sound.nodeIds.includes(current)) here = ' <span class="inv">IN THIS NODE</span>';
    else if (sound.nodeIds.some(id => stageNodes.includes(id))) here = ' <span class="inv">IN THIS STAGE</span>';
    if (isPlaying(sound)) here += ' <span class="inv">PLAYING</span>';
    return `<div class="cue ${sound.url ? '' : 'empty'}" data-cue="${esc(key)}"><b>${esc(sound.name)}</b>${here}<div class="sub">${esc(sound.note)}</div>`
      + `<div class="row"><input class="grow" id="url-${esc(key)}" placeholder="PASTE A YOUTUBE LINK" value="${esc(sound.url || '')}">`
      + `<button data-act="savecue" data-slot="${esc(key)}">SAVE</button>`
      + (sound.url ? `<button class="primary" data-act="playcue" data-slot="${esc(key)}">PLAY</button>` : '') + '</div></div>';
  };
  const rank = sound => (sound.nodeIds.includes(current) ? 0 : sound.nodeIds.some(id => stageNodes.includes(id)) ? 1 : 2);
  const ordered = state.snap.sounds.slice().sort((a, b) => rank(a) - rank(b));
  const group = kind => ordered.filter(sound => sound.kind === kind).map(cue).join('');
  return win('SOUND · MUSIC, AMBIENCE, EFFECTS',
    '<div class="sec">MUSIC · LOOPS</div>' + (group('music') || '<div class="sub">No music slots yet.</div>')
    + '<div class="sec">AMBIENCE · LOOPS UNDER THE MUSIC</div>' + (group('ambience') || '<div class="sub">No ambience slots yet.</div>')
    + '<div class="sec">EFFECTS · PLAY ONCE</div>' + (group('sound') || '<div class="sub">No effect slots yet.</div>')
    + '<div class="sec">ADD A SLOT</div><div class="row"><select id="cue-kind"><option value="music">music</option><option value="ambience">ambience</option><option value="sound">effect</option></select>'
    + '<input id="cue-name" class="grow" placeholder="NAME"><button data-act="addcue">ADD</button></div>');
}

/**
 * Description: Draws the window at the top of the right column that shows what is playing. It
 * has one row for each channel, with the cue's name, a STOP button, a volume control and the
 * player itself.
 * Inputs: none.
 * Outputs: none.
 * Constraints: the window is built once, when the campaign's windows are, and after that only
 * its words change. A volume control being dragged and a cue being played are never redrawn.
 */
function renderMixer() {
  const holder = document.getElementById('players');
  if (!holder) return;
  if (!holder.firstElementChild) {
    Object.values(state.channels).forEach(closePlayer);
    state.channels = {};
    holder.innerHTML = win('WHAT IS PLAYING', CHANNELS.map(([kind, label]) => channelRow(kind, label)).join(''));
    holder.querySelector('.tb').title = 'Click to fold. The sound goes on while the window is folded.';
  }
  const folded = Boolean(state.folded.players);
  const names = CHANNELS.map(([kind]) => state.channels[kind]).filter(Boolean).map(player => player.name.toUpperCase());
  holder.classList.toggle('folded', folded);
  setText(holder.querySelector('.tb span'), folded && names.length ? `PLAYING · ${names.join(' · ')}` : 'WHAT IS PLAYING');
  for (const [kind] of CHANNELS) {
    const row = holder.querySelector(`[data-channel="${kind}"]`);
    const player = state.channels[kind];
    const link = row.querySelector('.now');
    row.classList.toggle('idle', !player);
    setText(link, player ? player.name : 'NOTHING IS PLAYING');
    if (player) link.href = player.url;
    else link.removeAttribute('href');
    link.title = player ? `Open the link of ${player.name} in a new tab` : '';
    row.querySelector('.stop').disabled = !player;
    setText(row.querySelector('.level'), String(state.volumes[kind]));
    row.querySelector('.fader').style.setProperty('--level', `${state.volumes[kind]}%`);
    setText(row.querySelector('.trouble'), player ? player.trouble : '');
  }
}

/**
 * Description: Writes one channel's row of the window that shows what is playing.
 * Inputs:
 * - kind: the channel, which is a sound slot's kind.
 * - label: the channel's name on the screen.
 * Outputs: the row's HTML, with nothing playing in it.
 */
function channelRow(kind, label) {
  return `<div class="chan" data-channel="${kind}">`
    + `<div class="row"><b class="inv">${label}</b><a class="now grow" target="_blank" rel="noopener noreferrer"></a><button class="stop" data-act="stopcue" data-kind="${kind}">STOP</button></div>`
    + `<div class="row"><span class="small">VOLUME</span><input class="fader grow" type="range" min="0" max="100" step="5" value="${state.volumes[kind]}" data-volume="${kind}" aria-label="${label} VOLUME"><b class="level"></b></div>`
    + '<div class="sub trouble"></div><div class="media"></div></div>';
}

/**
 * Description: Changes a channel's volume while its control is moved, and remembers it.
 * Inputs:
 * - event: an input event from anywhere on the page.
 * Outputs: none.
 */
function onVolume(event) {
  const kind = event.target.dataset && event.target.dataset.volume;
  if (!kind) return;
  state.volumes[kind] = Number(event.target.value);
  localStorage.setItem(SAVED_VOLUMES, JSON.stringify(state.volumes));
  const player = state.channels[kind];
  if (player) {
    if (player.level === 0) tellYoutube(player, 'unMute');
    setLevel(player, state.volumes[kind]);
  }
  renderMixer();
}

/**
 * Description: Draws what the players' phones are showing now, and under it what each phone
 * privately holds.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderShown() {
  const shown = state.snap.campaign.shown;
  if (!shown) {
    return win("ON THE PLAYERS' PHONES", '<div class="sub">Nothing is being shown.</div>'
      + '<div class="small" style="margin-top:6px">Drag a filled picture slot, a read-aloud text or a sense line here to show it.</div>' + phoneRows());
  }
  const what = shown.kind === 'picture' ? `Picture: ${shown.title}` : shown.text;
  const picture = shown.kind === 'picture' && state.snap.pictures.find(item => item.id === shown.pictureId && item.filled);
  const thumb = picture
    ? `<img class="shown-thumb" src="/table/pictures/${picture.id}/file?v=${state.bust[`${picture.kind}/${picture.slug}`] || 0}" alt="${esc(picture.name)}">`
    : '';
  return win("ON THE PLAYERS' PHONES", `${thumb}<div class="ra pre scroll shown-text">${esc(what)}</div><button class="quiet" data-act="clearshown">CLEAR THE PHONES</button>${phoneRows()}`);
}

/**
 * Description: Draws the story's clues: the current node's first, then the rest of its stage's,
 * then all others. Each has three buttons for its state, and a found clue can be told to the
 * phones.
 * Inputs: none.
 * Outputs: the window's HTML, with the number of found clues in its title.
 */
function renderClues() {
  const { story, node, stage } = currentPlace();
  const clues = state.snap.clues;
  if (!clues.length) {
    return win('CLUES', '<div class="sub">The story names no clues yet. In the story file, a clue is a line like "- Clue **The Torn Ticket** What it means, for the Keeper only."</div>');
  }
  const titles = (list, ids) => list.filter(item => ids.includes(item.id)).map(item => item.title);
  const row = clue => {
    const places = titles(story.stages || [], clue.stageIds).concat(titles(story.nodes, clue.nodeIds)).join(' · ') || 'The whole story';
    const buttons = ['hidden', 'hinted', 'found'].map(to =>
      `<button class="${clue.state === to ? 'on' : ''}" data-act="setclue" data-slug="${esc(clue.slug)}" data-state="${to}">${to.toUpperCase()}</button>`).join('');
    return `<div class="clue"><b>${esc(clue.name)}</b><div class="small">${esc(places)}</div>`
      + (clue.remark ? `<div class="sub">${esc(clue.remark)}</div>` : '')
      + `<div class="row"><div class="seg grow">${buttons}</div>`
      + (clue.state === 'found' ? `<button data-act="tellclue" data-slug="${esc(clue.slug)}" title="Send the clue's name to every phone. The remark is not sent.">TELL</button>` : '')
      + '</div></div>';
  };
  const here = [], nearby = [], others = [];
  for (const clue of clues) {
    if (node && clue.nodeIds.includes(node.id)) here.push(clue);
    else if (stage && (clue.stageIds.includes(stage.id) || clue.nodeIds.some(id => stage.nodeIds.includes(id)))) nearby.push(clue);
    else others.push(clue);
  }
  const section = (label, list) => (list.length ? `<div class="sec">${label}</div>${list.map(row).join('')}` : '');
  const found = clues.filter(clue => clue.state === 'found').length;
  return win(`CLUES ${found}/${clues.length}`, '<div class="scroll">' + section('IN THIS NODE', here)
    + section('ELSEWHERE IN THIS STAGE', nearby) + section('THE REST OF THE STORY', others) + '</div>');
}

/**
 * Description: Draws one row for each investigator, with what their phone alone holds, how many
 * entries its clue file has, and a button that clears the private item. Something dropped on a
 * row goes to that phone only.
 * Inputs: none.
 * Outputs: the HTML of the rows, or nothing while nobody has joined.
 * Constraints: a row does not carry the class who, because a picture dropped on that class is
 * filed as a portrait.
 */
function phoneRows() {
  const row = investigator => {
    const held = investigator.privateShown;
    const picture = held && held.kind === 'picture' && state.snap.pictures.find(item => item.id === held.pictureId && item.filled);
    const thumb = picture
      ? `<img draggable="false" src="/table/pictures/${picture.id}/file?v=${state.bust[`${picture.kind}/${picture.slug}`] || 0}" alt="">`
      : '';
    const what = !held ? 'Nothing private.' : held.kind === 'picture' ? `Picture: ${held.title}` : held.text;
    return `<div class="onephone" data-phone="${investigator.id}">${thumb}<div class="grow"><b>${esc(investigator.name)}</b> <span class="small">CLUE FILE ${investigator.handoutCount}</span><div class="sub" title="${esc(what)}">${esc(what)}</div></div>`
      + (held ? `<button class="quiet" data-act="clearone" data-to="${investigator.id}">CLEAR</button>` : '') + '</div>';
  };
  const rows = state.snap.investigators.map(row).join('');
  return rows ? `<div class="onephones"><div class="sec">ONE PHONE ONLY · DROP ON A NAME</div>${rows}</div>` : '';
}

/**
 * Description: Draws the button that sends one picture or text to one investigator's phone. A
 * click opens a list of names under it, and a click on a name sends.
 * Inputs:
 * - kind: picture or text.
 * - value: the picture slot's id, or the words to send.
 * Outputs: the HTML, made of elements that may sit inside a paragraph.
 */
function oneButton(kind, value) {
  const item = `${kind}/${value}`;
  const open = state.picking === item;
  const names = state.snap.investigators.map(investigator =>
    `<button data-act="sendone" data-to="${investigator.id}" data-${kind}="${esc(value)}">${esc(investigator.name)}</button>`).join('');
  return `<button class="one ${open ? 'primary' : ''}" data-act="pickone" data-item="${esc(item)}" title="Send this to one investigator's phone only">ONE…</button>`
    + (open ? `<span class="names">${names || '<span class="sub">Nobody has joined yet.</span>'}</span>` : '');
}

/**
 * Description: Draws the Keeper's notes: links, text and pictures kept for later. They belong
 * to no campaign, so every campaign shows the same notes.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderNotes() {
  const notes = state.snap.notes || [];
  const card = note => {
    const key = `note/${note.id}`;
    const title = isWebLink(note.url)
      ? `<a href="${esc(note.url)}" target="_blank" rel="noopener noreferrer">${esc(note.title)}</a>`
      : esc(note.title);
    return `<div class="note ${state.armed === key ? 'armed' : ''}" data-act="arm" data-slot="${key}">`
      + `<b>${title}</b>`
      + (note.url ? `<div class="small url">${esc(note.url)}</div>` : '')
      + (note.body ? `<div class="pre sub">${esc(note.body)}</div>` : '')
      + (note.hasPicture ? `<img data-act="viewnote" data-id="${note.id}" draggable="true" data-drag="notepic" src="/table/notes/${note.id}/picture?v=${state.bust[key] || 0}" alt="${esc(note.title)}">` : '')
      + `<div class="row"><button data-act="choose" data-slot="${key}">${note.hasPicture ? 'CHANGE THE PICTURE' : 'ADD A PICTURE'}</button><span class="grow"></span>`
      + `<button class="quiet" data-act="delnote" data-id="${note.id}">${state.sure === note.id ? 'CLICK AGAIN TO DELETE' : 'DELETE'}</button></div></div>`;
  };
  const hint = state.armed && state.armed.startsWith('note/')
    ? 'A note is selected. Press Ctrl+V to paste a picture into it.'
    : 'Paste a picture, a link or some text anywhere outside a field and it is kept here as a new note. '
      + 'A picture, a link or some text dropped on this window is kept too.';
  return win('NOTES · KEPT FOR LATER',
    `<div class="small" style="margin-bottom:8px">${esc(hint)}</div>`
    + '<input id="note-title" placeholder="TITLE" style="width:100%"><input id="note-url" placeholder="LINK, IF THERE IS ONE" style="width:100%;margin-top:5px">'
    + '<textarea id="note-body" rows="2" placeholder="TEXT, IF THERE IS ANY" style="margin-top:5px"></textarea>'
    + '<div class="row" style="margin:5px 0 10px"><span class="grow"></span><button data-act="addnote">KEEP THIS NOTE</button></div>'
    + (notes.map(card).join('') || '<div class="sub">No notes yet.</div>'));
}

/**
 * Description: Draws the feed, newest line first.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderFeed() {
  const lines = state.snap.feed.map(line =>
    `<div class="ev">${esc(line.body)}<small>${new Date(line.at).toLocaleTimeString()}</small></div>`).join('');
  return win('FEED.LOG', `<div class="scroll">${lines || '<div class="sub">Nothing has happened yet.</div>'}</div>`);
}

/**
 * Description: Runs the action a clicked button names.
 * Inputs:
 * - name: the action's name, from the button's data-act.
 * - data: the button's other data attributes.
 * - target: the element that was clicked, or nothing.
 * Outputs: none.
 * Constraints: an action that changes only this page redraws at once. Any other action also
 * asks the server for the campaign again. Deleting a note, emptying a picture slot, loading the
 * example over text in the editor, and closing the editor with unsaved text each take a second
 * click.
 */
async function act(name, data, target) {
  const base = `/table/campaigns/${state.campaignId}`;
  state.message = '';
  state.messageSeen = '';
  if (!SURE_ACTS.includes(name)) state.sure = null;
  if (name !== 'pickone') state.picking = null;
  labelEditor();
  try {
    if (name === 'key') {
      state.key = document.getElementById('key').value.trim();
      sessionStorage.setItem(SAVED_KEY, state.key);
    } else if (name === 'lobby') {
      state.campaignId = null;
      state.snap = null;
      state.raw = null;
      state.lobby = null;
      state.armed = null;
      state.armedName = null;
      state.mapStage = null;
      state.sceneNode = null;
      localStorage.removeItem(SAVED_CAMPAIGN);
      app.innerHTML = '';
    } else if (name === 'open') {
      openCampaign(data.id);
    } else if (name === 'create') {
      const typed = document.getElementById('new-name').value.trim();
      const campaign = await api('POST', '/table/campaigns', { name: typed || 'The Harrow Files' });
      if (data.example) {
        const example = await (await fetch('/web/example_story.md')).text();
        await api('PUT', `/table/campaigns/${campaign.id}/story`, example, 'text/plain');
      }
      openCampaign(campaign.id);
    } else if (name === 'go') {
      if (data.node !== state.snap.campaign.currentNodeId || data.exit || data.event) await api('POST', `${base}/node`, { nodeId: data.node, via: moveVia(data) });
      state.mapStage = null;
      const column = document.getElementById('w-node') && document.getElementById('w-node').parentElement;
      if (column) column.scrollTop = 0;
      window.scrollTo(0, 0);
    } else if (name === 'stage') {
      const list = document.querySelector('#w-map .nodelist');
      if (list) list.scrollTop = 0;
      state.mapStage = data.stage;
    } else if (name === 'fold') {
      const holder = target && target.closest('[id^="w-"], #players');
      if (holder) {
        const window = holder.id === 'players' ? 'players' : holder.id.slice(2);
        state.folded[window] = !state.folded[window];
        localStorage.setItem(SAVED_FOLDED, JSON.stringify(state.folded));
      }
    } else if (name === 'send') {
      const node = state.snap.story.nodes.find(item => item.id === state.snap.campaign.currentNodeId);
      await api('POST', `${base}/show`, { kind: 'text', title: '', text: node.readAloud[Number(data.index)] });
    } else if (name === 'sendtext') {
      await api('POST', `${base}/show`, { kind: 'text', title: '', text: data.text });
    } else if (name === 'pickone') {
      state.picking = state.picking === data.item ? null : data.item;
    } else if (name === 'sendone') {
      const one = state.snap.investigators.find(investigator => investigator.id === data.to);
      if (!one) throw new Error('That investigator is not at this table, so nothing was sent.');
      const item = data.picture ? { kind: 'picture', pictureId: data.picture } : { kind: 'text', title: '', text: data.text };
      await api('POST', `${base}/show`, Object.assign(item, { investigatorId: one.id }));
      state.message = `Sent to ${one.name} only.`;
    } else if (name === 'clearone') {
      if (!data.to) throw new Error('No investigator was named, so nothing was cleared.');
      await api('POST', `${base}/show`, { kind: 'clear', investigatorId: data.to });
    } else if (name === 'setclue') {
      await api('PUT', `${base}/clues/${encodeURIComponent(data.slug)}`, { state: data.state });
    } else if (name === 'tellclue') {
      const clue = state.snap.clues.find(item => item.slug === data.slug);
      if (!clue) throw new Error('The story no longer names that clue, so nothing was sent.');
      await api('POST', `${base}/show`, { kind: 'text', title: clue.name, text: clue.name });
      state.message = `Every phone was told: ${clue.name}.`;
    } else if (name === 'resetlayout') {
      state.layout = DEFAULT_LAYOUT.map(column => column.slice());
      localStorage.removeItem(SAVED_LAYOUT);
      placeWindows();
    } else if (name === 'clearshown') {
      await api('POST', `${base}/show`, { kind: 'clear' });
    } else if (name === 'step') {
      state.step = Number(data.step);
    } else if (name === 'adjust') {
      await api('POST', `/table/investigators/${data.id}/adjust`, { field: data.field, delta: Number(data.sign) * state.step });
    } else if (name === 'arm') {
      state.armed = state.armed === data.slot ? null : data.slot;
      state.armedName = null;
    } else if (name === 'choose') {
      state.armed = data.slot;
      state.armedName = null;
      fileInput.click();
    } else if (name === 'addpic') {
      const typed = document.getElementById('pic-name').value.trim();
      if (!/[\p{L}\p{N}]/u.test(typed)) throw new Error('Give the new slot a name with letters or digits in it first.');
      state.armed = `${document.getElementById('pic-kind').value}/${slug(typed)}`;
      state.armedName = typed;
      fileInput.click();
    } else if (name === 'addnote') {
      const field = id => document.getElementById(id);
      const note = { title: field('note-title').value, url: asWebLink(field('note-url').value), body: field('note-body').value };
      if (!note.title.trim() && !note.url.trim() && !note.body.trim()) throw new Error('Type a title, a link or some text first.');
      await api('POST', '/table/notes', note);
      for (const id of ['note-title', 'note-url', 'note-body']) field(id).value = '';
      state.message = 'Note kept.';
    } else if (name === 'delnote') {
      if (state.sure !== data.id) {
        state.sure = data.id;
      } else {
        state.sure = null;
        if (state.armed === `note/${data.id}`) state.armed = null;
        await api('DELETE', `/table/notes/${data.id}`);
      }
    } else if (name === 'viewnote') {
      overlay.innerHTML = '<div class="dim middle"><div class="panel wide"><div class="tb"><i></i><span>NOTE</span></div><div class="wb">'
        + `<img class="notepic" src="/table/notes/${data.id}/picture" alt="">`
        + '<div class="row" style="margin-top:8px"><span class="grow"></span><button class="quiet" data-act="closeeditor">CLOSE</button></div></div></div></div>';
      return;
    } else if (name === 'showpic') {
      await api('POST', `${base}/show`, { kind: 'picture', pictureId: data.id });
    } else if (name === 'clearpic') {
      if (state.sure !== data.slot) {
        state.sure = data.slot;
      } else {
        state.sure = null;
        const shown = state.snap.campaign.shown;
        const picture = state.snap.pictures.find(item => `${item.kind}/${item.slug}` === data.slot);
        if (shown && shown.kind === 'picture' && picture && shown.pictureId === picture.id) await api('POST', `${base}/show`, { kind: 'clear' });
        for (const one of state.snap.investigators) {
          const held = one.privateShown;
          if (picture && held && held.pictureId === picture.id) await api('POST', `${base}/show`, { kind: 'clear', investigatorId: one.id });
        }
        await api('DELETE', `${base}/pictures/${data.slot}/file`);
      }
    } else if (name === 'savecue') {
      const field = document.getElementById(`url-${data.slot}`);
      const link = asWebLink(field.value);
      await api('PUT', `${base}/sounds/${data.slot}`, { url: link });
      field.value = link;
      state.message = link ? 'Link saved.' : 'Link removed.';
    } else if (name === 'addcue') {
      const typed = document.getElementById('cue-name').value.trim();
      if (!/[\p{L}\p{N}]/u.test(typed)) throw new Error('Give the new slot a name with letters or digits in it first.');
      await api('PUT', `${base}/sounds/${document.getElementById('cue-kind').value}/${slug(typed)}`, { name: typed });
      document.getElementById('cue-name').value = '';
    } else if (name === 'playcue') {
      playCue(data.slot);
    } else if (name === 'stopcue') {
      stopChannel(data.kind);
    } else if (name === 'scene') {
      await setScene();
    } else if (name === 'autoscene') {
      state.autoScene = !state.autoScene;
      localStorage.setItem(SAVED_AUTO_SCENE, state.autoScene ? '1' : '0');
      state.message = state.autoScene
        ? 'AUTO is on. The next node the table moves to sets its own scene.'
        : 'AUTO is off. A scene is set only when you click.';
    } else if (name.startsWith('clock-')) {
      await clockAct(name, data);
    } else if (name === 'editor') {
      return await openEditor();
    } else if (name === 'gaps') {
      return await openGaps();
    } else if (name === 'joinqr') {
      return await openJoinQr();
    } else if (name === 'import') {
      return await importStory();
    } else if (name === 'example') {
      const source = document.getElementById('source');
      if (source.value.trim() && state.sure !== 'example') {
        state.sure = 'example';
      } else {
        state.sure = null;
        source.value = await (await fetch('/web/example_story.md')).text();
      }
      return labelEditor();
    } else if (name === 'closeeditor') {
      const source = document.getElementById('source');
      if (state.editor && source && source.value !== state.editor.source && state.sure !== 'closeeditor') {
        state.sure = 'closeeditor';
        return labelEditor();
      }
      state.sure = null;
      state.editor = null;
      overlay.innerHTML = '';
    }
  } catch (error) {
    state.message = error.message;
  }
  render();
  if (!LOCAL_ACTS.includes(name)) poll();
}

/**
 * Description: Remembers a campaign as the open one and clears the lobby.
 * Inputs:
 * - id: the campaign id.
 * Outputs: none.
 */
function openCampaign(id) {
  state.campaignId = id;
  state.sceneNode = null;
  localStorage.setItem(SAVED_CAMPAIGN, id);
  state.snap = null;
  state.raw = null;
  state.drawn = {};
  app.innerHTML = '';
}

/**
 * Description: Puts a picture file into a slot or a note. This is how a pasted or dropped
 * picture is filed as a character, a location or an item, or kept with a note.
 * Inputs:
 * - key: the slot as kind/slug, or a note as note/id.
 * - file: the picture as a File or Blob.
 * Outputs: none.
 * Constraints: a slot or note that was selected is no longer selected once its picture is
 * filed, so a second paste does not replace the picture.
 */
async function uploadPicture(key, file) {
  if (!file.type.startsWith('image/')) {
    state.message = 'That is not a picture.';
    return render();
  }
  if (file.size > MAX_PICTURE_BYTES) {
    const size = (file.size / 1048576).toFixed(1);
    state.message = `That picture is ${size} MB. The largest a slot takes is 16 MB, so save it smaller and try again.`;
    return render();
  }
  const name = state.armedName ? `?name=${encodeURIComponent(state.armedName)}` : '';
  state.armedName = null;
  try {
    if (key.startsWith('note/')) {
      await api('PUT', `/table/notes/${key.slice(5)}/picture`, file, file.type);
    } else {
      await api('PUT', `/table/campaigns/${state.campaignId}/pictures/${key}/file${name}`, file, file.type);
    }
    state.bust[key] = (state.bust[key] || 0) + 1;
    state.message = key.startsWith('note/') ? 'Picture added to the note.' : `Picture filed under ${key}.`;
    if (state.armed === key) state.armed = null;
    if (name && document.getElementById('pic-name')) document.getElementById('pic-name').value = '';
  } catch (error) {
    state.message = `The picture was not filed. ${error.message}`;
  }
  poll();
}

/**
 * Description: Files a picture pasted from the clipboard into the selected slot or note. With
 * nothing selected, a pasted picture becomes a new note, and so does a link or text pasted
 * outside a field.
 * Inputs:
 * - event: the paste event.
 * Outputs: none.
 * Constraints: a paste into a field that carries text is left to the field, even when the
 * clipboard also holds a picture of that text, as it does after copying from a spreadsheet.
 */
function onPaste(event) {
  if (!state.campaignId || !state.snap) return;
  const inField = ['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName) && event.target.type !== 'range';
  const item = Array.from(event.clipboardData.items).find(entry => entry.type.startsWith('image/'));
  const text = (event.clipboardData.getData('text/plain') || '').trim();
  if (item && !(inField && text)) {
    event.preventDefault();
    if (state.armed) uploadPicture(state.armed, item.getAsFile());
    else keepNote({ title: `Pasted picture, ${new Date().toLocaleString()}` }, item.getAsFile());
    return;
  }
  if (inField || !text) return;
  event.preventDefault();
  keepWords(text);
}

/**
 * Description: Keeps a pasted or dropped link or piece of text as a new note.
 * Inputs:
 * - text: the link or the text, trimmed.
 * Outputs: none.
 * Constraints: text that is one web address becomes a note with a link. Any other text becomes
 * a note whose title is its first line.
 */
function keepWords(text) {
  const isLink = /^https?:\/\/\S+$/.test(text);
  keepNote(isLink ? { title: text.replace(/^https?:\/\/(www\.)?/, '').slice(0, 70), url: text }
    : { title: text.split('\n')[0].slice(0, 70), body: text });
}

/**
 * Description: Keeps something pasted as a new note.
 * Inputs:
 * - note: the note's title, and its link or text when it has one.
 * - file: a picture to put in the note, or nothing.
 * Outputs: none.
 */
async function keepNote(note, file) {
  try {
    const made = await api('POST', '/table/notes', note);
    state.message = 'Kept as a new note.';
    if (file) return uploadPicture(`note/${made.id}`, file);
  } catch (error) {
    state.message = `The note was not kept. ${error.message}`;
  }
  poll();
}

/**
 * Description: Notes what a drag that begins on this page is carrying: a window by its title
 * bar, a filled picture slot, a note's picture, or a piece of text.
 * Inputs:
 * - event: the dragstart event.
 * Outputs: none.
 * Constraints: only an element marked with data-drag starts such a drag. A link, a selection or
 * any other picture is dragged as the browser drags it, and is then treated like something
 * dragged in from another program.
 */
function onDragStart(event) {
  const source = event.target;
  const kind = state.snap && source.dataset && source.dataset.drag;
  const holder = kind === 'window' && source.closest('[id^="w-"]');
  if (!kind || (kind === 'window' && !holder)) return;
  if (kind === 'window') {
    state.drag = { kind, name: holder.id.slice(2) };
    setTimeout(() => { if (state.drag && state.drag.kind === 'window') document.querySelector('.area').classList.add('moving'); }, 0);
  } else if (kind === 'slot') {
    state.drag = { kind, key: source.dataset.slot, id: source.dataset.id };
  } else if (kind === 'notepic') {
    state.drag = { kind, id: source.dataset.id };
  } else {
    state.drag = { kind, text: (source.dataset.text || source.textContent).trim() };
    event.dataTransfer.setData('text/plain', state.drag.text);
  }
  event.dataTransfer.setData(DRAG_TYPE, kind);
  event.dataTransfer.effectAllowed = kind === 'window' ? 'move' : 'copy';
}

/**
 * Description: Lets a drag be dropped where a drop does something, and marks that place.
 * Inputs:
 * - event: the dragover event.
 * Outputs: none.
 * Constraints: a file or a link may be dropped anywhere, so that the browser does not open it
 * in place of this page. A link over a field is left to the field.
 */
function onDragOver(event) {
  const kind = carried(event);
  const plan = dropPlan(event);
  markDrop(plan);
  if (plan || kind === 'file' || (kind === 'link' && !inField(event.target))) event.preventDefault();
  if (plan && state.drag) event.dataTransfer.dropEffect = kind === 'window' ? 'move' : 'copy';
}

/**
 * Description: Removes the drop marks when a drag leaves the page.
 * Inputs:
 * - event: the dragleave event.
 * Outputs: none.
 */
function onDragLeave(event) {
  const outside = event.clientX <= 0 || event.clientY <= 0 || event.clientX >= innerWidth || event.clientY >= innerHeight;
  if (outside) markDrop(null);
}

/**
 * Description: Does what the place under a drop is for. A file or a link dropped anywhere else
 * is refused with a message.
 * Inputs:
 * - event: the drop event.
 * Outputs: none.
 */
function onDrop(event) {
  const kind = carried(event);
  const plan = dropPlan(event);
  const handled = plan || kind === 'file' || (kind === 'link' && !inField(event.target));
  if (handled) event.preventDefault();
  endDrag();
  if (plan) return plan.run();
  if (!handled) return;
  state.message = kind === 'file'
    ? 'Drop a picture on a picture slot, an investigator, a note or the notes window.'
    : 'Drop a link on a sound slot, the notes window or the phones window.';
  render();
}

/**
 * Description: Forgets the drag, removes the drop marks and draws what was held back.
 * Inputs: none.
 * Outputs: none.
 */
function endDrag() {
  markDrop(null);
  if (!state.drag) return;
  state.drag = null;
  const area = document.querySelector('.area');
  if (area) area.classList.remove('moving');
  render();
}

/**
 * Description: Works out what a drag would do if it were dropped where it is now.
 * Inputs:
 * - event: a dragover or drop event.
 * Outputs: null when a drop here does nothing. Otherwise an object with run, the function that
 * does the drop, and the place to mark: either on, the element the drop lands on, or column and
 * next, the column a window would move to and the window it would sit above.
 * Constraints: run reads the dropped data, so it must be called inside the drop event. A drop
 * among the rows for one phone never counts as a drop on the phones window, so that a near miss
 * does not send a private thing to everyone.
 */
function dropPlan(event) {
  const kind = carried(event);
  const at = event.target.closest ? event.target : event.target.parentElement;
  if (!kind || !at || !state.campaignId || !state.snap) return null;
  if (kind === 'window') return windowPlan(event, at);
  const drag = state.drag;
  const picture = kind === 'file' || kind === 'slot' || kind === 'notepic';
  const words = kind === 'text' || kind === 'link';
  const slot = at.closest('.slot');
  const who = at.closest('.who');
  const note = at.closest('.note');
  const cue = at.closest('.cue');
  const phones = at.closest('#w-shown');
  const notes = at.closest('#w-notes');

  if (picture && slot && !(drag && drag.key === slot.dataset.slot)) {
    const key = slot.dataset.slot;
    return { on: slot, run: () => dropPicture(event, drag, key) };
  }
  if (picture && who) {
    const id = who.dataset.who;
    return { on: who, run: () => dropPortrait(event, drag, id) };
  }
  if (kind === 'file' && note) {
    const key = note.dataset.slot;
    return { on: note, run: () => dropPicture(event, drag, key) };
  }
  if (at.closest('.onephones')) {
    const row = at.closest('.onephone');
    if (!row || kind === 'file') return null;
    const id = row.dataset.phone;
    return { on: row, run: () => dropOnOnePhone(event, drag, id) };
  }
  if (phones && kind !== 'file') return { on: phones, run: () => dropOnPhones(event, drag) };
  if (cue && words) {
    const key = cue.dataset.cue;
    return { on: cue, run: () => dropOnCue(event, drag, key) };
  }
  if (notes && (kind === 'file' || (words && !inField(at)))) return { on: notes, run: () => dropOnNotes(event, drag) };
  return null;
}

/**
 * Description: Works out where a window being dragged would land: in the column under the
 * pointer, above the first window whose middle is below the pointer.
 * Inputs:
 * - event: a dragover or drop event.
 * - at: the element under the pointer.
 * Outputs: null outside the columns, or where the window is already. Otherwise the column, the
 * window it would sit above or null for the end of the column, and run, which moves it.
 */
function windowPlan(event, at) {
  const column = at.closest('.area > div');
  if (!column) return null;
  const index = Array.from(column.parentElement.children).indexOf(column);
  const others = Array.from(column.children).filter(child => child.id.startsWith('w-') && child.id !== `w-${state.drag.name}`);
  const next = others.find(holder => {
    const box = holder.getBoundingClientRect();
    return event.clientY < box.top + box.height / 2;
  }) || null;
  const layout = movedLayout(state.drag.name, index, next ? next.id.slice(2) : null);
  if (JSON.stringify(layout) === JSON.stringify(state.layout)) return null;
  return { column, next, run: () => moveWindow(layout) };
}

/**
 * Description: Puts a dropped picture into a slot or a note. The picture is a file from another
 * program, or a copy of a slot's picture or of a note's picture.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null for a file.
 * - key: the slot as kind/slug, or a note as note/id.
 * - name: the name for a slot that does not exist yet, or nothing.
 * Outputs: none.
 * Constraints: a place that already has a picture takes a second drop before it is replaced.
 */
async function dropPicture(event, drag, key, name) {
  const file = drag ? null : event.dataTransfer.files[0];
  if (!drag && !file) {
    state.message = 'That drag carried no picture file.';
    return render();
  }
  if (!sureToReplace(key)) return render();
  let picture = file;
  if (drag) {
    try {
      const reply = await fetch(drag.kind === 'slot' ? `/table/pictures/${drag.id}/file` : `/table/notes/${drag.id}/picture`);
      if (!reply.ok) throw new Error(`The server said ${reply.status}.`);
      picture = await reply.blob();
    } catch (error) {
      state.message = `The picture was not copied. ${error.message}`;
      return render();
    }
  }
  state.armed = key;
  state.armedName = name || null;
  uploadPicture(key, picture);
}

/**
 * Description: Files a dropped picture as an investigator's portrait, which is the character
 * slot with the investigator's name.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null for a file.
 * - id: the investigator's id.
 * Outputs: none.
 */
function dropPortrait(event, drag, id) {
  const investigator = state.snap.investigators.find(item => item.id === id);
  const key = investigator ? `character/${slug(investigator.name)}` : '';
  if (!key || key.endsWith('/')) {
    state.message = 'That investigator has no name to file a portrait under.';
    return render();
  }
  if (drag && drag.key === key) return;
  dropPicture(event, drag, key, investigator.name);
}

/**
 * Description: Shows what was dropped on the phones window on the players' phones: a filled
 * picture slot, or a piece of text.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null.
 * Outputs: none.
 * Constraints: a note's picture is refused, because the server shows slot pictures only.
 */
function dropOnPhones(event, drag) {
  if (drag && drag.kind === 'slot') return act('showpic', { id: drag.id });
  if (drag && drag.kind === 'notepic') {
    state.message = 'A note\'s picture cannot go to the phones. Drop it on a picture slot, then drag that slot here.';
    return render();
  }
  const text = droppedWords(event, drag).text;
  if (!text) {
    state.message = 'That drag carried no text.';
    return render();
  }
  act('sendtext', { text });
}

/**
 * Description: Sends what was dropped on an investigator's row of the phones window to that
 * investigator's phone only: a filled picture slot, or a piece of text.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null.
 * - id: the investigator's id.
 * Outputs: none.
 * Constraints: a note's picture is refused, because the server shows slot pictures only.
 */
function dropOnOnePhone(event, drag, id) {
  if (drag && drag.kind === 'slot') return act('sendone', { to: id, picture: drag.id });
  const text = droppedWords(event, drag).text;
  if (text) return act('sendone', { to: id, text });
  state.message = drag && drag.kind === 'notepic'
    ? 'A note\'s picture cannot go to a phone. Drop it on a picture slot, then drag that slot here.'
    : 'That drag carried no text.';
  render();
}

/**
 * Description: Saves a dropped link in a sound slot.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null.
 * - key: the sound slot as kind/slug.
 * Outputs: none.
 */
function dropOnCue(event, drag, key) {
  const link = asWebLink(droppedWords(event, drag).link);
  const field = document.getElementById(`url-${key}`);
  if (!isWebLink(link) || !field) {
    state.message = 'That is not a link, so the sound slot was left as it was.';
    return render();
  }
  field.value = link;
  act('savecue', { slot: key });
}

/**
 * Description: Keeps what was dropped on the notes window as a new note: a picture file, a link
 * or a piece of text.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null.
 * Outputs: none.
 */
function dropOnNotes(event, drag) {
  const file = drag ? null : event.dataTransfer.files[0];
  const text = droppedWords(event, drag).text;
  if (file && file.type.startsWith('image/')) return keepNote({ title: (file.name || 'Dropped picture').slice(0, 70) }, file);
  if (!file && text) return keepWords(text);
  state.message = file ? 'That is not a picture.' : 'That drag carried nothing to keep.';
  render();
}

/**
 * Description: Asks for a second drop before a drop replaces a picture.
 * Inputs:
 * - key: the slot as kind/slug, or a note as note/id.
 * Outputs: true when the drop may go ahead, because the place has no picture or because this is
 * the second drop on it. False after setting the message that asks for the second drop.
 * Constraints: the second drop must come within MESSAGE_MS, while the message is on screen.
 */
function sureToReplace(key) {
  const token = `replace:${key}`;
  const holds = key.startsWith('note/')
    ? (state.snap.notes || []).some(note => `note/${note.id}` === key && note.hasPicture)
    : state.snap.pictures.some(picture => `${picture.kind}/${picture.slug}` === key && picture.filled);
  const again = state.sure === token && Date.now() - state.sureAt <= MESSAGE_MS;
  state.sure = holds && !again ? token : null;
  state.sureAt = Date.now();
  if (state.sure) {
    const place = key.startsWith('note/') ? 'That note' : `Slot ${key}`;
    state.message = `${place} already has a picture. Drop again within ten seconds to replace it.`;
  }
  return !state.sure;
}

/**
 * Description: Shows where a drop would land, and removes the mark from anywhere else.
 * Inputs:
 * - plan: what dropPlan returned, or null to remove every mark.
 * Outputs: none.
 */
function markDrop(plan) {
  const on = plan && plan.on;
  for (const old of document.querySelectorAll('.dropping')) {
    if (old !== on) old.classList.remove('dropping');
  }
  if (on) on.classList.add('dropping');
  if (!plan || !plan.column) return dropSlot.remove();
  if (dropSlot.parentElement !== plan.column || dropSlot.nextElementSibling !== plan.next) plan.column.insertBefore(dropSlot, plan.next);
}

/**
 * Description: Tells what a drag is carrying.
 * Inputs:
 * - event: a dragover or drop event.
 * Outputs: window, slot, notepic or text for a drag that began on this page. For anything else,
 * file, link or text by the types of data it carries, or null when it carries none of these.
 */
function carried(event) {
  if (state.drag) return state.drag.kind;
  const types = Array.from((event.dataTransfer && event.dataTransfer.types) || []);
  if (types.includes('Files')) return 'file';
  if (types.includes('text/uri-list')) return 'link';
  return types.includes('text/plain') ? 'text' : null;
}

/**
 * Description: Reads the text and the link a drop carries.
 * Inputs:
 * - event: the drop event.
 * - drag: what this page was dragging, or null.
 * Outputs: text, the dropped text or else its link, and link, the dropped link or else its text.
 * Both are trimmed, and empty when the drop carries neither.
 */
function droppedWords(event, drag) {
  if (drag) return { text: drag.text || '', link: drag.text || '' };
  const listed = (event.dataTransfer.getData('text/uri-list') || '').split(/\r?\n/).map(line => line.trim());
  const link = listed.find(line => line && !line.startsWith('#')) || '';
  const text = (event.dataTransfer.getData('text/plain') || '').trim();
  return { text: text || link, link: link || text };
}

/**
 * Description: Tells whether an element is a field that takes typed text.
 * Inputs:
 * - element: the element under the pointer.
 * Outputs: true for an input or a text area.
 */
function inField(element) {
  return ['INPUT', 'TEXTAREA'].includes(element.tagName);
}

/**
 * Description: Plays a sound slot's link on this computer, on the channel of the slot's kind.
 * Music and ambience loop, and an effect plays once. The three channels play together. A
 * YouTube link plays in YouTube's embedded player. Any other link plays as an audio file, when
 * it starts with http or https. A link of any other kind is not played.
 * Inputs:
 * - key: the slot as kind/slug.
 * Outputs: none.
 * Constraints: what the channel was playing fades out while the new cue starts.
 */
function playCue(key) {
  const sound = state.snap.sounds.find(item => `${item.kind}/${item.slug}` === key);
  if (!sound || !sound.url) return;
  if (!isWebLink(sound.url)) {
    state.message = 'That link is not a web address, so it was not played.';
    return;
  }
  renderMixer();
  const media = document.querySelector(`#players [data-channel="${sound.kind}"] .media`);
  if (!media) return;
  stopChannel(sound.kind);
  const holder = document.createElement('div');
  holder.className = 'player';
  const player = {
    kind: sound.kind, key, url: sound.url, name: sound.name, holder, level: state.volumes[sound.kind],
    audio: null, frame: null, heard: false, begun: false, failed: false, trouble: '', greeting: null, fading: null,
  };
  state.channels[sound.kind] = player;
  const video = youtubeId(sound.url);
  const loops = sound.kind !== 'sound';
  if (video) startVideo(player, video, loops);
  else startAudio(player, loops);
  media.appendChild(holder);
  if (player.audio) resumeChannel(player);
  renderMixer();
}

/**
 * Description: Puts a YouTube video into a player and opens a line to it for its volume.
 * Inputs:
 * - player: the channel's new player.
 * - video: the video's id.
 * - loops: true to play it again when it ends.
 * Outputs: none.
 * Constraints: YouTube drops a command sent before its player is ready, so the greeting is
 * repeated until the player answers. After GREET_TRIES the row says that it did not.
 */
function startVideo(player, video, loops) {
  const frame = document.createElement('iframe');
  frame.allow = 'autoplay; encrypted-media';
  frame.referrerPolicy = 'strict-origin-when-cross-origin';
  frame.src = `${YOUTUBE}/embed/${video}?autoplay=1&enablejsapi=1&playsinline=1&origin=${encodeURIComponent(location.origin)}`
    + (loops ? `&loop=1&playlist=${video}` : '');
  let tries = 0;
  const greet = () => {
    if (++tries > GREET_TRIES) {
      clearInterval(player.greeting);
      player.trouble = 'YouTube is not answering, so the volume control may do nothing.';
      return renderMixer();
    }
    postToYoutube(player, { event: 'listening' });
    setLevel(player, player.level);
  };
  frame.addEventListener('load', () => {
    if (player.heard || player.greeting) return;
    player.greeting = setInterval(greet, GREET_MS);
    greet();
  });
  player.frame = frame;
  player.holder.appendChild(frame);
}

/**
 * Description: Puts an audio file into a player at the channel's volume.
 * Inputs:
 * - player: the channel's new player.
 * - loops: true to play it again when it ends.
 * Outputs: none.
 */
function startAudio(player, loops) {
  const audio = document.createElement('audio');
  audio.loop = loops;
  audio.src = player.url;
  audio.addEventListener('ended', () => endChannel(player));
  audio.addEventListener('error', () => failChannel(player, 'This link did not play as an audio file.'));
  player.audio = audio;
  player.holder.classList.add('bare');
  player.holder.appendChild(audio);
  setLevel(player, player.level);
}

/**
 * Description: Reads what a YouTube player reports: that it is ready, that it began or ended,
 * or that it cannot play the video here.
 * Inputs:
 * - event: a message event.
 * Outputs: none.
 * Constraints: a message from any other site, or from a frame that is not on a channel, is
 * ignored.
 */
function onPlayerMessage(event) {
  if (event.origin !== YOUTUBE) return;
  const player = Object.values(state.channels).find(item => item.frame && item.frame.contentWindow === event.source);
  if (!player) return;
  let data = null;
  try {
    data = JSON.parse(event.data);
  } catch (ignored) {
    return;
  }
  if (!data) return;
  if (!player.heard) {
    player.heard = true;
    clearInterval(player.greeting);
    if (!player.failed) player.trouble = '';
    tellYoutube(player, 'addEventListener', 'onStateChange');
    tellYoutube(player, 'addEventListener', 'onError');
    if (player.level > 0) tellYoutube(player, 'unMute');
    setLevel(player, player.level);
    renderMixer();
  }
  if (data.event === 'onReady') setLevel(player, player.level);
  if (data.event === 'onError') return failChannel(player, `YouTube will not play this video here (error ${data.info}). Click its name to open it in a new tab.`);
  const phase = data.event === 'onStateChange' ? data.info : data.info && data.info.playerState;
  if (phase === 1 && !player.begun) {
    player.begun = true;
    setLevel(player, player.level);
  }
  if (phase === 0 && player.begun && player.kind === 'sound') endChannel(player);
}

/**
 * Description: Tells whether a sound slot's cue is playing on its channel now.
 * Inputs:
 * - sound: a sound slot.
 * Outputs: true when the channel holds this cue with the link the slot has now, and the cue
 * has not failed.
 */
function isPlaying(sound) {
  const player = state.channels[sound.kind];
  return Boolean(player && !player.failed && player.key === `${sound.kind}/${sound.slug}` && player.url === sound.url);
}

/**
 * Description: Lets a cue that is on a channel go on, in case it was paused.
 * Inputs:
 * - player: the channel's player.
 * Outputs: none.
 */
function resumeChannel(player) {
  tellYoutube(player, 'playVideo');
  if (!player.audio) return;
  player.audio.play().catch(error => {
    if (error.name === 'NotAllowedError') failChannel(player, 'The browser held this sound back. Press PLAY in the SOUND window.');
  });
}

/**
 * Description: Marks a cue that could not be played, and says why in its row.
 * Inputs:
 * - player: the channel's player.
 * - why: the sentence to show.
 * Outputs: none.
 */
function failChannel(player, why) {
  if (state.channels[player.kind] !== player) return;
  player.failed = true;
  player.trouble = why;
  render();
}

/**
 * Description: Clears a channel whose cue has played to its end.
 * Inputs:
 * - player: the channel's player.
 * Outputs: none.
 */
function endChannel(player) {
  if (state.channels[player.kind] !== player) return;
  delete state.channels[player.kind];
  closePlayer(player);
  render();
}

/**
 * Description: Takes a cue off its channel and fades it out over FADE_MS.
 * Inputs:
 * - kind: the channel.
 * Outputs: none.
 * Constraints: the channel is free at once, so a new cue can start while the old one fades.
 */
function stopChannel(kind) {
  const player = state.channels[kind];
  if (!player) return;
  delete state.channels[kind];
  player.holder.classList.add('leaving');
  const from = player.level;
  const began = Date.now();
  player.fading = setInterval(() => {
    const left = 1 - (Date.now() - began) / FADE_MS;
    if (left <= 0) closePlayer(player);
    else setLevel(player, from * left);
  }, FADE_STEP_MS);
  renderMixer();
}

/**
 * Description: Ends a player and removes it from the page.
 * Inputs:
 * - player: the player.
 * Outputs: none.
 */
function closePlayer(player) {
  clearInterval(player.greeting);
  clearInterval(player.fading);
  if (player.audio) player.audio.pause();
  player.holder.remove();
}

/**
 * Description: Sets how loud one player is.
 * Inputs:
 * - player: the player.
 * - level: the volume from 0 to 100.
 * Outputs: none.
 */
function setLevel(player, level) {
  player.level = level;
  if (player.audio) player.audio.volume = level / 100;
  tellYoutube(player, 'setVolume', Math.round(level));
}

/**
 * Description: Sends a command to a YouTube player.
 * Inputs:
 * - player: the player. One that holds an audio file is left alone.
 * - command: the name of the command, as YouTube's player API spells it.
 * - value: the command's one argument, or nothing.
 * Outputs: none.
 */
function tellYoutube(player, command, value) {
  postToYoutube(player, { event: 'command', func: command, args: value === undefined ? [] : [value] });
}

/**
 * Description: Posts one message into a YouTube player's frame.
 * Inputs:
 * - player: the player. One that holds an audio file is left alone.
 * - message: the message's fields.
 * Outputs: none.
 */
function postToYoutube(player, message) {
  const inside = player.frame && player.frame.contentWindow;
  if (inside) inside.postMessage(JSON.stringify({ ...message, id: player.key, channel: 'widget' }), YOUTUBE);
}

/**
 * Description: Completes a typed link that has no scheme, so that youtu.be/abc is kept as a
 * web address.
 * Inputs:
 * - typed: the link as typed.
 * Outputs: the trimmed link, with https:// in front when it looks like a web address without
 * one. An empty link stays empty.
 * Constraints: only text without spaces that has a dot in its host name is completed. Anything
 * else is returned as typed, and the server refuses it with its own message.
 */
function asWebLink(typed) {
  const link = (typed || '').trim();
  return /^[^\s/:]+\.[^\s/:]+(\/\S*)?$/.test(link) ? `https://${link}` : link;
}

/**
 * Description: Tells whether a link is a web address that is safe to open or play.
 * Inputs:
 * - url: a link, or nothing.
 * Outputs: true when the link starts with http or https.
 */
function isWebLink(url) {
  return /^https?:\/\//i.test(url || '');
}

/**
 * Description: Finds the video id in a YouTube link.
 * Inputs:
 * - url: a web address.
 * Outputs: the video id, or null when the address is not a YouTube video.
 */
function youtubeId(url) {
  const match = url.match(/(?:youtube\.com\/(?:watch\?(?:.*&)?v=|shorts\/|embed\/|live\/)|youtu\.be\/|music\.youtube\.com\/watch\?(?:.*&)?v=)([A-Za-z0-9_-]{6,})/);
  return match ? match[1] : null;
}

/**
 * Description: Opens the story file editor with the campaign's current source.
 * Inputs: none.
 * Outputs: none.
 * Constraints: the text the editor opened with is read back from the field, because a field
 * changes the line endings of what is put in it.
 */
async function openEditor() {
  if (!state.campaignId) return;
  const source = await api('GET', `/table/campaigns/${state.campaignId}/story`, undefined, undefined, true);
  state.editor = { source: '' };
  overlay.innerHTML = '<div class="dim middle"><div class="panel wide"><div class="tb"><i></i><span>STORY FILE</span></div><div class="wb">'
    + '<div class="sub">One file is one story. <b class="inv">## Heading</b> starts a node. <b class="inv">&gt; text</b> is read aloud. '
    + '<b class="inv">- [label](#node-id)</b> is an action that leads to a node. <b class="inv">- Roll **Skill** (hard)</b> with indented <b class="inv">- pass:</b> and <b class="inv">- fail:</b> lines is a roll. '
    + '<b class="inv">- Sanity 1/1D4</b> is a Sanity check. <b class="inv">- Character **Name**</b>, <b class="inv">- Location **Name**</b> and <b class="inv">- Item **Name**</b> make picture slots. '
    + '<b class="inv">- Music **Name**</b> and <b class="inv">- Sound **Name**</b> make sound slots, and may end with a link. '
    + '<b class="inv">- At **18:00** [label](#node-id)</b> is an event the game clock brings, and <b class="inv">(30 min)</b> after an action is the game time it takes.</div>'
    + '<textarea id="source" rows="22" spellcheck="false" style="margin-top:8px"></textarea><div id="editor-msg"></div>'
    + '<div class="row" style="margin-top:8px"><button class="primary" data-act="import">IMPORT</button><button id="editor-example" data-act="example">LOAD THE EXAMPLE</button><span class="grow"></span><button id="editor-close" class="quiet" data-act="closeeditor">CLOSE</button></div>'
    + '</div></div></div>';
  document.getElementById('source').value = source;
  state.editor.source = document.getElementById('source').value;
}

/**
 * Description: Sends the editor's text to the server and shows the errors or the summary. Text
 * that was imported counts as saved, so the editor then closes on one click.
 * Inputs: none.
 * Outputs: none.
 */
async function importStory() {
  const message = document.getElementById('editor-msg');
  const text = document.getElementById('source').value;
  try {
    const done = await api('PUT', `/table/campaigns/${state.campaignId}/story`, text, 'text/plain');
    if (state.editor) state.editor.source = text;
    const warnings = done.warnings.map(line => `<div>${esc(line)}</div>`).join('');
    message.innerHTML = `<div class="msg">Imported: ${esc(done.title)}. ${done.nodes} nodes, ${done.pictureSlots} picture slots, ${done.soundSlots} sound slots.${warnings ? '<div class="sec" style="margin-top:6px">WARNINGS</div>' + warnings : ''}</div>`;
    poll();
  } catch (error) {
    message.innerHTML = `<div class="msg"><b>${esc(error.message)}</b>${(error.details || []).map(line => `<div>${esc(line)}</div>`).join('')}</div>`;
  }
}

/**
 * Description: Writes the labels of the story file editor's two guarded buttons. A button that
 * is waiting for its second click says so.
 * Inputs: none.
 * Outputs: none.
 */
function labelEditor() {
  const example = document.getElementById('editor-example');
  const close = document.getElementById('editor-close');
  if (example) example.textContent = state.sure === 'example' ? 'REPLACE THE TEXT? CLICK AGAIN' : 'LOAD THE EXAMPLE';
  if (close) close.textContent = state.sure === 'closeeditor' ? 'DISCARD THE CHANGES? CLICK AGAIN' : 'CLOSE';
}

/**
 * Description: Opens the list of what the campaign still needs: pictures without a file,
 * sounds without a link, and nodes without read-aloud text or Keeper notes.
 * Inputs: none.
 * Outputs: none.
 */
async function openGaps() {
  if (!state.campaignId) return;
  const report = await api('GET', `/table/campaigns/${state.campaignId}/gaps`, undefined, undefined, true);
  overlay.innerHTML = '<div class="dim middle"><div class="panel wide"><div class="tb"><i></i><span>WHAT IS MISSING</span></div><div class="wb">'
    + `<div class="pre scroll" style="max-height:66vh">${esc(report)}</div>`
    + '<div class="row" style="margin-top:8px"><span class="grow"></span><button class="quiet" data-act="closeeditor">CLOSE</button></div>'
    + '</div></div></div>';
}

/**
 * Description: Opens the panel with the QR code that a phone's camera reads to join, and the
 * address and join code as text under it.
 * Inputs: none.
 * Outputs: none.
 * Constraints: when the server listens on this computer only, the panel says so and no code is
 * fetched. The picture is fetched by script, because an image element cannot send the Keeper's
 * key.
 */
async function openJoinQr() {
  const snap = state.snap;
  if (!state.campaignId || !snap) return;
  let inner = `<div>${esc(PHONES_CLOSED)}</div>`;
  if (snap.phonesCanConnect) {
    const picture = await api('GET', `/table/campaigns/${state.campaignId}/join-qr`, undefined, undefined, true);
    const host = snap.lanAddress || location.hostname;
    const address = `http://${host}${location.port ? ':' + location.port : ''}/play`;
    inner = `<img alt="QR code for joining" src="data:image/svg+xml;charset=utf-8,${encodeURIComponent(picture)}" style="display:block;width:100%;max-width:60vh;margin:0 auto">`
      + `<div style="margin-top:9px;text-align:center">${esc(address)}</div>`
      + `<div style="text-align:center">JOIN CODE <b class="inv">${esc(snap.campaign.joinCode)}</b></div>`
      + '<div class="sub" style="margin-top:6px;text-align:center">Point a phone\'s camera at this code to join.</div>';
  }
  overlay.innerHTML = '<div class="dim middle"><div class="panel wide"><div class="tb"><i></i><span>JOIN BY QR</span></div><div class="wb">'
    + inner
    + '<div class="row" style="margin-top:8px"><span class="grow"></span><button class="quiet" data-act="closeeditor">CLOSE</button></div>'
    + '</div></div></div>';
}

/**
 * Description: Finds where the table is in the story.
 * Inputs: none.
 * Outputs: the story, the current node and the stage that node is under. Each is null or
 * undefined when there is none. A story imported before stages existed has no stages.
 */
function currentPlace() {
  const story = state.snap.story;
  const node = story && story.nodes.find(item => item.id === state.snap.campaign.currentNodeId);
  const stage = node && (story.stages || []).find(item => item.id === node.stageId);
  return { story, node, stage };
}

/**
 * Description: Wraps content in a Style A window.
 * Inputs:
 * - title: the text in the title bar.
 * - inner: the HTML inside the window.
 * Outputs: the window's HTML. Clicking the title bar of one of the campaign's windows folds
 * the window down to that bar, or opens it again. Dragging that bar moves the window.
 */
function win(title, inner) {
  return `<div class="win"><div class="tb" data-act="fold"><i></i><span>${title}</span></div><div class="wb">${inner}</div></div>`;
}

/**
 * Description: Reads where the Keeper put the windows, as this browser remembers it.
 * Inputs: none.
 * Outputs: the windows of each of the three columns, top to bottom. Every window is in it once:
 * a name the page does not know is dropped, and a window the saved places leave out goes to the
 * end of its first column.
 */
function readLayout() {
  let saved = null;
  try {
    saved = JSON.parse(localStorage.getItem(SAVED_LAYOUT));
  } catch (ignored) {
    saved = null;
  }
  const seen = new Set();
  const layout = DEFAULT_LAYOUT.map((column, index) =>
    (Array.isArray(saved) && Array.isArray(saved[index]) ? saved[index] : [])
      .filter(name => WINDOWS.includes(name) && !seen.has(name) && seen.add(name)));
  DEFAULT_LAYOUT.forEach((column, index) => {
    for (const name of column) {
      if (!seen.has(name)) layout[index].push(name);
    }
  });
  return layout;
}

/**
 * Description: Moves the windows to new places and remembers them in this browser.
 * Inputs:
 * - layout: the windows of each column, top to bottom.
 * Outputs: none.
 */
function moveWindow(layout) {
  state.layout = layout;
  localStorage.setItem(SAVED_LAYOUT, JSON.stringify(layout));
  placeWindows();
  render();
}

/**
 * Description: Works out the places of the windows after one of them moves.
 * Inputs:
 * - name: the window that moves.
 * - column: the number of the column it moves to, from 0.
 * - before: the window it would sit above, or null for the end of the column.
 * Outputs: the windows of each column, top to bottom.
 */
function movedLayout(name, column, before) {
  const layout = state.layout.map(names => names.filter(other => other !== name));
  const at = before ? layout[column].indexOf(before) : -1;
  layout[column].splice(at < 0 ? layout[column].length : at, 0, name);
  return layout;
}

/**
 * Description: Puts each window's element where state.layout says it belongs. A window that is
 * already in its place is not touched. A moved window keeps what was typed in it and how far it
 * was scrolled.
 * Inputs: none.
 * Outputs: none.
 * Constraints: the third column starts with the element that holds the sound players, which
 * stays first.
 */
function placeWindows() {
  const columns = document.querySelectorAll('.area > div');
  if (columns.length < 3) return;
  state.layout.forEach((names, index) => {
    let above = index === 2 ? document.getElementById('players') : null;
    for (const name of names) {
      const holder = document.getElementById(`w-${name}`);
      const spot = above ? above.nextElementSibling : columns[index].firstElementChild;
      if (holder !== spot) {
        const kept = keepTyping(holder);
        columns[index].insertBefore(holder, spot);
        restoreTyping(holder, kept);
        if (name === 'map') centreMap();
      }
      above = holder;
    }
  });
}

/**
 * Description: Reads which windows the Keeper folded, as this browser remembers them.
 * Inputs: none.
 * Outputs: an object with a true entry for each folded window's name.
 */
function readFolded() {
  try {
    return JSON.parse(localStorage.getItem(SAVED_FOLDED)) || {};
  } catch (ignored) {
    return {};
  }
}

/**
 * Description: Reads each channel's volume, as this browser remembers it.
 * Inputs: none.
 * Outputs: a volume from 0 to 100 for each channel. A channel with no usable saved volume gets
 * its value from DEFAULT_VOLUMES.
 */
function readVolumes() {
  let saved = null;
  try {
    saved = JSON.parse(localStorage.getItem(SAVED_VOLUMES));
  } catch (ignored) {
    saved = null;
  }
  const volumes = { ...DEFAULT_VOLUMES };
  for (const kind of Object.keys(volumes)) {
    const level = saved && saved[kind];
    if (Number.isFinite(level) && level >= 0 && level <= 100) volumes[kind] = level;
  }
  return volumes;
}

/**
 * Description: Changes an element's text only when it is different.
 * Inputs:
 * - element: the element.
 * - text: the text it should hold.
 * Outputs: none.
 */
function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

/**
 * Description: Replaces an element's HTML only when it changed.
 * Inputs:
 * - id: the element's id.
 * - html: the HTML it should hold.
 * Outputs: none.
 */
function setHtml(id, html) {
  if (state.drawn[`#${id}`] !== html) {
    state.drawn[`#${id}`] = html;
    document.getElementById(id).innerHTML = html;
  }
}

/**
 * Description: Calls the server with the Keeper's key.
 * Inputs:
 * - method: the HTTP method.
 * - path: the path on this server.
 * - body: an object to send as JSON, or a string or a file to send as it is, or nothing.
 * - type: the content type of a string or file body.
 * - asText: true to return the reply as text.
 * Outputs: the parsed reply. A failed call throws an Error with status, message and details.
 * A call the server never answered throws an Error with offline set and no status.
 */
async function api(method, path, body, type, asText) {
  const options = { method, headers: { 'x-keeper-key': state.key || '' } };
  if (typeof body === 'string' || body instanceof Blob) {
    options.headers['content-type'] = type || 'text/plain';
    options.body = body;
  } else if (body !== undefined) {
    options.headers['content-type'] = 'application/json';
    options.body = JSON.stringify(body);
  }
  let response;
  let text;
  try {
    response = await fetch(path, options);
    text = await response.text();
  } catch (failure) {
    const error = new Error('The server is not answering.');
    error.offline = true;
    throw error;
  }
  if (!response.ok) {
    let data = null;
    try { data = JSON.parse(text); } catch (ignored) { data = null; }
    const error = new Error(data && data.error ? data.error.message : `The server said ${response.status}.`);
    error.status = response.status;
    error.details = data && data.error ? data.error.details : null;
    throw error;
  }
  if (asText) return text;
  return text ? JSON.parse(text) : null;
}

/**
 * Description: Makes a slot id from a typed name, by the same rule the server uses.
 * Inputs:
 * - name: the typed name.
 * Outputs: the name in lower case with letters, digits and hyphens only.
 */
function slug(name) {
  return name.trim().toLowerCase().replace(/[^\p{L}\p{N} -]/gu, '').replace(/ /g, '-');
}

/**
 * Description: Makes text safe to place inside HTML.
 * Inputs:
 * - text: any value.
 * Outputs: the text with the five special characters escaped.
 */
function esc(text) {
  return String(text === null || text === undefined ? '' : text)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}
