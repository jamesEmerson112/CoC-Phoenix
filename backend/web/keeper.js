/**
 * The Keeper's desktop view: the story map, the current node, the five senses of its stage,
 * the table of investigators, picture slots, music and sound slots, the Keeper's notes, and
 * the feed.
 *
 * Contents:
 * - start, poll, render: the page's loop
 * - renderLobby: choosing or creating a campaign
 * - renderMap, renderNode, renderSenses, renderTable, renderPictures, renderSounds, renderShown,
 *   renderNotes, renderFeed: one function for each window
 * - currentPlace: the current node and the stage it is under
 * - notesHtml: Keeper notes as paragraphs and small headings
 * - layoutMap, centreMap: placing the diagram's nodes and keeping the current one in view
 * - act: every button's action, by name
 * - uploadPicture, playCue: filling a picture slot or a note, and playing a sound slot
 * - keepNote: keeping a pasted picture, link or piece of text as a new note
 * - openEditor, importStory: the story file editor
 * - openGaps: the list of what the campaign is still missing
 */

const SAVED_KEY = 'phoenix.keeperKey';
const SAVED_CAMPAIGN = 'phoenix.campaign';
const POLL_MS = 2000;
const MAP_WIDTH = 560;
const MAP_BOX_ROOM = 104;
const MAX_PICTURE_BYTES = 16 * 1024 * 1024;
const WINDOWS = ['map', 'table', 'notes', 'node', 'senses', 'pictures', 'sounds', 'shown', 'feed'];
const SENSE_ROWS = [['sight', 'SEE'], ['hearing', 'HEAR'], ['smell', 'SMELL'], ['touch', 'FEEL'], ['taste', 'TASTE']];

const state = {
  key: null,
  campaignId: localStorage.getItem(SAVED_CAMPAIGN),
  snap: null,
  lobby: null,
  drawn: {},
  step: 1,
  armed: null,
  bust: {},
  editor: null,
  message: '',
};

const app = document.getElementById('app');
const overlay = document.getElementById('overlay');
const fileInput = document.getElementById('file');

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
    if (target) act(target.dataset.act, target.dataset, target);
  });
  document.addEventListener('keydown', event => {
    if (event.key === 'Enter' && event.target.id === 'key') act('key', {});
  });
  document.addEventListener('paste', onPaste);
  document.addEventListener('dragover', event => { if (event.target.closest('.slot, .note')) event.preventDefault(); });
  document.addEventListener('drop', onDrop);
  fileInput.onchange = () => {
    if (fileInput.files[0] && state.armed) uploadPicture(state.armed, fileInput.files[0]);
    fileInput.value = '';
  };

  poll();
  setInterval(poll, POLL_MS);
}

/**
 * Description: Fetches the campaign, or the list of campaigns, and redraws.
 * Inputs: none.
 * Outputs: none.
 */
async function poll() {
  if (!state.key) return renderKeyPrompt();
  try {
    if (state.campaignId) {
      state.snap = await api('GET', `/table/campaigns/${state.campaignId}`);
    } else {
      state.lobby = await api('GET', '/table/campaigns');
    }
  } catch (error) {
    if (error.status === 401) {
      state.key = null;
      sessionStorage.removeItem(SAVED_KEY);
      return renderKeyPrompt('That key was refused.');
    }
    if (error.status === 404) return act('lobby');
    return;
  }
  render();
}

/**
 * Description: Draws the lobby or the campaign's windows. A window is redrawn only when its
 * HTML changed, so a field being typed in keeps its text.
 * Inputs: none.
 * Outputs: none.
 */
function render() {
  if (!state.campaignId) return renderLobby();
  if (!state.snap) return;
  if (!document.getElementById('w-map')) {
    app.innerHTML = '<div class="area">'
      + '<div><div id="w-map"></div><div id="w-table"></div><div id="w-notes"></div></div>'
      + '<div><div id="w-node"></div><div id="w-pictures"></div></div>'
      + '<div><div id="players"></div><div id="w-senses"></div><div id="w-sounds"></div><div id="w-shown"></div><div id="w-feed"></div></div></div>';
    state.drawn = {};
  }
  const html = {
    map: renderMap(), sounds: renderSounds(), node: renderNode(), senses: renderSenses(), pictures: renderPictures(),
    table: renderTable(), notes: renderNotes(), shown: renderShown(), feed: renderFeed(),
  };
  for (const name of WINDOWS) {
    if (state.drawn[name] !== html[name]) {
      state.drawn[name] = html[name];
      document.getElementById(`w-${name}`).innerHTML = html[name];
      if (name === 'map') centreMap();
    }
  }
  renderBars();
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
    ? `<span>PHONES OPEN ${esc(address)}</span>`
    : `<span title="${esc(closed)}">PHONES CANNOT CONNECT · THIS COMPUTER ONLY</span>`;
  const menubar = `<span>◆ PHOENIX</span><span class="on">${esc(snap.campaign.name.toUpperCase())}</span>`
    + `<span>JOIN CODE <b class="on">${esc(snap.campaign.joinCode)}</b></span>${phones}`
    + '<span class="r"></span><button data-act="gaps">WHAT IS MISSING</button><button data-act="editor">STORY FILE</button><button data-act="lobby">CAMPAIGNS</button>';
  setHtml('menubar', menubar);

  const nodes = snap.story ? snap.story.nodes.length : 0;
  const filled = snap.pictures.filter(picture => picture.filled).length;
  const linked = snap.sounds.filter(sound => sound.url).length;
  const online = snap.investigators.filter(investigator => investigator.online).length;
  setHtml('taskbar', `<span class="on">TABLE</span><span>${nodes} NODES</span><span>PICTURES ${filled}/${snap.pictures.length}</span>`
    + `<span>SOUNDS ${linked}/${snap.sounds.length}</span><span>PLAYERS ${online}/${snap.investigators.length} CONNECTED</span>`
    + (state.message ? `<span class="on">${esc(state.message)}</span>` : ''));
}

/**
 * Description: Asks for the Keeper's key when the page has none.
 * Inputs:
 * - message: a line to show above the field, or nothing.
 * Outputs: none. A prompt that is already on screen is left alone, so a key being typed is
 * not wiped by the next poll.
 */
function renderKeyPrompt(message) {
  if (document.getElementById('key') && !message) return;
  setHtml('menubar', '<span>◆ PHOENIX</span><span class="on">KEEPER</span>');
  setHtml('taskbar', '');
  app.innerHTML = '<div class="area"><div>' + win('KEEPER KEY',
    `<div>${esc(message || 'Type the Keeper key. The server prints it when it starts.')}</div>`
    + '<div class="row" style="margin-top:8px"><input id="key" class="grow" type="password"><button class="primary" data-act="key">OPEN</button></div>')
    + '</div></div>';
}

/**
 * Description: Draws the list of campaigns and the form that makes a new one.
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
    state.drawn = { lobby: html };
    app.innerHTML = html;
  }
}

/**
 * Description: Draws the story as a diagram with the current node inverted, and as a list
 * grouped by stage. A story with many nodes in one row gets a diagram wider than the window.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderMap() {
  const story = state.snap.story;
  if (!story) {
    return win('STORY.MAP', '<div>No story yet.</div><button class="btn primary" data-act="editor">PASTE A STORY FILE</button>');
  }
  const current = state.snap.campaign.currentNodeId;
  const layout = layoutMap(story);
  const boxWidth = layout.boxWidth;
  let backLines = '';
  let lines = '';
  let boxes = '';

  for (const edge of layout.edges) {
    const from = layout.at[edge.from];
    const to = layout.at[edge.to];
    if (!from || !to) continue;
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
    const line = `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${back ? '#3a3a3c' : '#e8e2d4'}" stroke-width="1" ${edge.roll ? 'stroke-dasharray="4 3"' : ''} marker-end="url(#${back ? 'arrow-back' : 'arrow'})"/>`;
    if (back) backLines += line; else lines += line;
  }
  for (const node of story.nodes) {
    const place = layout.at[node.id];
    const now = node.id === current;
    const outer = node.isEnding || node.id === story.startNodeId;
    const x = place.x - boxWidth / 2;
    const y = place.y - 15;
    const letters = Math.max(6, Math.floor(boxWidth / 6.6));
    const label = node.title.length > letters ? node.title.slice(0, letters - 1) + '…' : node.title;
    boxes += `<g class="node ${now ? 'now' : ''}" data-act="go" data-node="${esc(node.id)}"><title>${esc(node.title)}</title>`
      + (outer ? `<rect x="${x - 3}" y="${y - 3}" width="${boxWidth + 6}" height="36" fill="#0b0b0c" stroke="#e8e2d4"/>` : '')
      + `<rect x="${x}" y="${y}" width="${boxWidth}" height="30" fill="${now ? '#e8e2d4' : '#0b0b0c'}" stroke="#e8e2d4"/>`
      + `<text x="${place.x}" y="${place.y + 4}" text-anchor="middle">${esc(label)}</text></g>`;
  }
  const wide = layout.width > MAP_WIDTH;
  const marker = (id, colour) => `<marker id="${id}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0 L8 4 L0 8 z" fill="${colour}"/></marker>`;
  const svg = `<svg viewBox="0 0 ${layout.width} ${layout.height}" ${wide ? `style="width:${layout.width}px"` : ''} xmlns="http://www.w3.org/2000/svg">`
    + `<defs>${marker('arrow', '#e8e2d4')}${marker('arrow-back', '#3a3a3c')}</defs>`
    + backLines + lines + boxes + '</svg>';
  const here = layout.at[current];
  const hint = 'A solid line is an action. A dashed line is a roll result. A faint line leads back to an earlier node. Click a node to move the table there.'
    + (wide ? ' The map is wider than this window, so it scrolls sideways.' : '');
  const stages = story.stages || [];
  let list = '';
  let lastStage = null;
  for (const node of story.nodes) {
    const stage = stages.find(item => item.id === node.stageId);
    if (stage && stage.id !== lastStage) {
      list += `<div class="sec">${esc(stage.title.toUpperCase())}</div>`;
      lastStage = stage.id;
    }
    list += `<button data-act="go" data-node="${esc(node.id)}" class="${node.id === current ? 'on' : ''}">${esc(node.title)}${node.isEnding ? ' · ENDING' : ''}</button>`;
  }
  return win('STORY.MAP · ' + esc(story.title.toUpperCase()),
    `<div class="map" data-x="${here ? here.x : 0}">${svg}</div><div class="small" style="margin:6px 0">${hint}</div><div class="nodelist scroll">${list}</div>`);
}

/**
 * Description: Places every node of the story in rows by its distance from the start.
 * Inputs:
 * - story: the compiled story graph.
 * Outputs: the canvas size, the box width, each node's centre, and the edges to draw.
 */
function layoutMap(story) {
  const edges = [];
  for (const node of story.nodes) {
    for (const exit of node.exits) edges.push({ from: node.id, to: exit.target, roll: false });
    for (const roll of node.rolls) {
      for (const result of roll.results) {
        if (result.target) edges.push({ from: node.id, to: result.target, roll: true });
      }
    }
  }
  const depth = {};
  const queue = story.startNodeId ? [story.startNodeId] : [];
  if (story.startNodeId) depth[story.startNodeId] = 0;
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
  for (const node of story.nodes) {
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
  map.scrollLeft = Number(map.dataset.x) - map.clientWidth / 2;
}

/**
 * Description: Draws the current node: read-aloud text, notes, checks, rolls and exits.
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

  if (node.readAloud.length) html += '<div class="sec" style="margin-top:10px">READ ALOUD</div>';
  node.readAloud.forEach((text, index) => {
    html += `<div class="ra pre">${esc(text)}</div><button data-act="send" data-index="${index}">SEND TO THE PLAYERS' PHONES</button>`;
  });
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
  if (node.exits.length) html += '<div class="sec">WHAT THE INVESTIGATORS CAN DO</div>';
  for (const exit of node.exits) {
    html += `<button class="exit" data-act="go" data-node="${esc(exit.target)}">${esc(exit.label)}<small>leads to ${esc(title(exit.target))}${exit.remark ? ' · ' + esc(exit.remark) : ''}</small></button>`;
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
  for (const [sense, label] of SENSE_ROWS) {
    const whole = (stage ? stage.senses : []).filter(line => line.sense === sense).map(line => `<p>${esc(line.text)}</p>`);
    const local = here.filter(line => line.sense === sense).map(line => `<p><span class="inv">HERE</span> ${esc(line.text)}</p>`);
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
    `<div class="who ${investigator.online ? '' : 'off'}"><div class="l1"><i class="dot ${investigator.online ? 'on' : ''}"></i><b>${esc(investigator.name)}</b><span class="sub">${esc(investigator.career || '')} · ${investigator.online ? 'connected' : 'away'}</span></div>`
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
      ? `<img src="/table/pictures/${picture.id}/file?v=${state.bust[key] || 0}" alt="">`
      : `<span>${picture.kind.toUpperCase()}</span>`;
    return `<div class="slot ${state.armed === key ? 'armed' : ''}" data-act="arm" data-slot="${esc(key)}" title="${esc(picture.note)}">`
      + `<div class="ph ${picture.filled ? '' : 'dither'}">${inside}</div><b>${esc(picture.name)}</b><div class="sub">${esc(picture.note || picture.kind)}</div>`
      + `<div class="row"><button data-act="choose" data-slot="${esc(key)}">FILE</button>`
      + (picture.filled ? `<button data-act="showpic" data-id="${picture.id}">SHOW</button><button class="quiet" data-act="clearpic" data-slot="${esc(key)}">CLEAR</button>` : '')
      + '</div></div>';
  };
  const section = (label, list) => list.length ? `<div class="sec">${label}</div><div class="slots">${list.map(card).join('')}</div>` : '';
  const armed = state.armed && !state.armed.startsWith('note/')
    ? `Slot ${state.armed} is selected. Press Ctrl+V to paste a picture into it.`
    : 'Click a slot, then press Ctrl+V to paste a picture into it. You can also drop a file on a slot.';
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
 * Description: Draws the music and sound slots, each with its link field. The slots the
 * current node names come first, then those of its stage.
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
    return `<div class="cue ${sound.url ? '' : 'empty'}"><b>${esc(sound.name)}</b>${here}<div class="sub">${esc(sound.note)}</div>`
      + `<div class="row"><input class="grow" id="url-${esc(key)}" placeholder="PASTE A YOUTUBE LINK" value="${esc(sound.url || '')}">`
      + `<button data-act="savecue" data-slot="${esc(key)}">SAVE</button>`
      + (sound.url ? `<button class="primary" data-act="playcue" data-slot="${esc(key)}">PLAY</button>` : '') + '</div></div>';
  };
  const rank = sound => (sound.nodeIds.includes(current) ? 0 : sound.nodeIds.some(id => stageNodes.includes(id)) ? 1 : 2);
  const ordered = state.snap.sounds.slice().sort((a, b) => rank(a) - rank(b));
  const music = ordered.filter(sound => sound.kind === 'music');
  const effects = ordered.filter(sound => sound.kind === 'sound');
  return win('SOUND · MUSIC AND EFFECTS',
    '<div class="sec">MUSIC</div>' + (music.map(cue).join('') || '<div class="sub">No music slots yet.</div>')
    + '<div class="sec">SOUND EFFECTS</div>' + (effects.map(cue).join('') || '<div class="sub">No sound slots yet.</div>')
    + '<div class="sec">ADD A SLOT</div><div class="row"><select id="cue-kind"><option value="music">music</option><option value="sound">sound</option></select>'
    + '<input id="cue-name" class="grow" placeholder="NAME"><button data-act="addcue">ADD</button></div>'
    + '<div class="row" style="margin-top:8px"><button class="quiet grow" data-act="stopcue" data-kind="music">STOP MUSIC</button><button class="quiet grow" data-act="stopcue" data-kind="sound">STOP SOUND</button></div>');
}

/**
 * Description: Draws what the players' phones are showing now.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderShown() {
  const shown = state.snap.campaign.shown;
  if (!shown) return win("ON THE PLAYERS' PHONES", '<div class="sub">Nothing is being shown.</div>');
  const what = shown.kind === 'picture' ? `Picture: ${shown.title}` : shown.text;
  return win("ON THE PLAYERS' PHONES", `<div class="ra pre">${esc(what)}</div><button class="quiet" data-act="clearshown">CLEAR THE PHONES</button>`);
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
    const title = note.url
      ? `<a href="${esc(note.url)}" target="_blank" rel="noopener noreferrer">${esc(note.title)}</a>`
      : esc(note.title);
    return `<div class="note ${state.armed === key ? 'armed' : ''}" data-act="arm" data-slot="${key}">`
      + `<b>${title}</b>`
      + (note.url ? `<div class="small url">${esc(note.url)}</div>` : '')
      + (note.body ? `<div class="pre sub">${esc(note.body)}</div>` : '')
      + (note.hasPicture ? `<img data-act="viewnote" data-id="${note.id}" src="/table/notes/${note.id}/picture?v=${state.bust[key] || 0}" alt="${esc(note.title)}">` : '')
      + `<div class="row"><button data-act="choose" data-slot="${key}">${note.hasPicture ? 'CHANGE THE PICTURE' : 'ADD A PICTURE'}</button><span class="grow"></span>`
      + `<button class="quiet" data-act="delnote" data-id="${note.id}">${state.sure === note.id ? 'CLICK AGAIN TO DELETE' : 'DELETE'}</button></div></div>`;
  };
  const hint = state.armed && state.armed.startsWith('note/')
    ? 'A note is selected. Press Ctrl+V to paste a picture into it.'
    : 'Paste a picture, a link or some text anywhere outside a field and it is kept here as a new note.';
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
 * Outputs: none.
 */
async function act(name, data) {
  const base = `/table/campaigns/${state.campaignId}`;
  state.message = '';
  if (name !== 'delnote') state.sure = null;
  try {
    if (name === 'key') {
      state.key = document.getElementById('key').value.trim();
      sessionStorage.setItem(SAVED_KEY, state.key);
    } else if (name === 'lobby') {
      state.campaignId = null;
      state.snap = null;
      state.lobby = null;
      localStorage.removeItem(SAVED_CAMPAIGN);
      app.innerHTML = '';
      document.getElementById('players') && (document.getElementById('players').innerHTML = '');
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
      await api('POST', `${base}/node`, { nodeId: data.node });
    } else if (name === 'send') {
      const node = state.snap.story.nodes.find(item => item.id === state.snap.campaign.currentNodeId);
      await api('POST', `${base}/show`, { kind: 'text', title: '', text: node.readAloud[Number(data.index)] });
    } else if (name === 'clearshown') {
      await api('POST', `${base}/show`, { kind: 'clear' });
    } else if (name === 'step') {
      state.step = Number(data.step);
    } else if (name === 'adjust') {
      await api('POST', `/table/investigators/${data.id}/adjust`, { field: data.field, delta: Number(data.sign) * state.step });
    } else if (name === 'arm') {
      state.armed = data.slot;
    } else if (name === 'choose') {
      state.armed = data.slot;
      fileInput.click();
    } else if (name === 'addpic') {
      const typed = document.getElementById('pic-name').value.trim();
      if (!typed) throw new Error('Give the new slot a name first.');
      state.armed = `${document.getElementById('pic-kind').value}/${slug(typed)}`;
      state.armedName = typed;
      fileInput.click();
    } else if (name === 'addnote') {
      const field = id => document.getElementById(id);
      const note = { title: field('note-title').value, url: field('note-url').value, body: field('note-body').value };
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
      await api('DELETE', `${base}/pictures/${data.slot}/file`);
    } else if (name === 'savecue') {
      await api('PUT', `${base}/sounds/${data.slot}`, { url: document.getElementById(`url-${data.slot}`).value });
      state.message = 'Link saved.';
    } else if (name === 'addcue') {
      const typed = document.getElementById('cue-name').value.trim();
      if (!typed) throw new Error('Give the new slot a name first.');
      await api('PUT', `${base}/sounds/${document.getElementById('cue-kind').value}/${slug(typed)}`, { name: typed });
    } else if (name === 'playcue') {
      playCue(data.slot);
    } else if (name === 'stopcue') {
      const player = document.getElementById(`player-${data.kind}`);
      if (player) player.remove();
    } else if (name === 'editor') {
      return openEditor();
    } else if (name === 'gaps') {
      return openGaps();
    } else if (name === 'import') {
      return importStory();
    } else if (name === 'example') {
      document.getElementById('source').value = await (await fetch('/web/example_story.md')).text();
      return;
    } else if (name === 'closeeditor') {
      state.editor = null;
      overlay.innerHTML = '';
    }
  } catch (error) {
    state.message = error.message;
  }
  poll();
}

/**
 * Description: Remembers a campaign as the open one and clears the lobby.
 * Inputs:
 * - id: the campaign id.
 * Outputs: none.
 */
function openCampaign(id) {
  state.campaignId = id;
  localStorage.setItem(SAVED_CAMPAIGN, id);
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
 */
function onPaste(event) {
  if (!state.campaignId || !state.snap) return;
  const inField = ['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName);
  const item = Array.from(event.clipboardData.items).find(entry => entry.type.startsWith('image/'));
  if (item) {
    event.preventDefault();
    if (state.armed) uploadPicture(state.armed, item.getAsFile());
    else keepNote({ title: `Pasted picture, ${new Date().toLocaleString()}` }, item.getAsFile());
    return;
  }
  const text = (event.clipboardData.getData('text/plain') || '').trim();
  if (inField || !text) return;
  event.preventDefault();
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
 * Description: Files a picture dropped on a slot or on a note.
 * Inputs:
 * - event: the drop event.
 * Outputs: none.
 */
function onDrop(event) {
  const slot = event.target.closest('.slot, .note');
  if (!slot || !event.dataTransfer.files[0]) return;
  event.preventDefault();
  state.armed = slot.dataset.slot;
  uploadPicture(state.armed, event.dataTransfer.files[0]);
}

/**
 * Description: Plays a sound slot's link on this computer. Music and effects each have one
 * player, so an effect can play over the music. A YouTube link plays in YouTube's embedded
 * player. Any other link plays as an audio file.
 * Inputs:
 * - key: the slot as kind/slug.
 * Outputs: none.
 */
function playCue(key) {
  const sound = state.snap.sounds.find(item => `${item.kind}/${item.slug}` === key);
  if (!sound || !sound.url) return;
  const video = youtubeId(sound.url);
  const loop = sound.kind === 'music';
  const media = video
    ? `<iframe src="https://www.youtube.com/embed/${video}?autoplay=1${loop ? `&loop=1&playlist=${video}` : ''}" allow="autoplay; encrypted-media" referrerpolicy="strict-origin-when-cross-origin"></iframe>`
    : `<audio controls autoplay ${loop ? 'loop' : ''} src="${esc(sound.url)}"></audio>`;
  const existing = document.getElementById(`player-${sound.kind}`);
  if (existing) existing.remove();
  const holder = document.createElement('div');
  holder.id = `player-${sound.kind}`;
  holder.innerHTML = win(`NOW PLAYING · ${esc(sound.kind.toUpperCase())}`,
    `<b>${esc(sound.name)}</b><div class="player">${media}</div><div class="sub" style="margin-top:5px"><a href="${esc(sound.url)}" target="_blank" rel="noopener">Open the link in a new tab</a> if it does not play here.</div>`);
  document.getElementById('players').appendChild(holder);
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
 */
async function openEditor() {
  if (!state.campaignId) return;
  const source = await api('GET', `/table/campaigns/${state.campaignId}/story`, undefined, undefined, true);
  state.editor = { message: '', details: [] };
  overlay.innerHTML = '<div class="dim middle"><div class="panel wide"><div class="tb"><i></i><span>STORY FILE</span></div><div class="wb">'
    + '<div class="sub">One file is one story. <b class="inv">## Heading</b> starts a node. <b class="inv">&gt; text</b> is read aloud. '
    + '<b class="inv">- [label](#node-id)</b> is an action that leads to a node. <b class="inv">- Roll **Skill** (hard)</b> with indented <b class="inv">- pass:</b> and <b class="inv">- fail:</b> lines is a roll. '
    + '<b class="inv">- Sanity 1/1D4</b> is a Sanity check. <b class="inv">- Character **Name**</b>, <b class="inv">- Location **Name**</b> and <b class="inv">- Item **Name**</b> make picture slots. '
    + '<b class="inv">- Music **Name**</b> and <b class="inv">- Sound **Name**</b> make sound slots, and may end with a link.</div>'
    + '<textarea id="source" rows="22" spellcheck="false" style="margin-top:8px"></textarea><div id="editor-msg"></div>'
    + '<div class="row" style="margin-top:8px"><button class="primary" data-act="import">IMPORT</button><button data-act="example">LOAD THE EXAMPLE</button><span class="grow"></span><button class="quiet" data-act="closeeditor">CLOSE</button></div>'
    + '</div></div></div>';
  document.getElementById('source').value = source;
}

/**
 * Description: Sends the editor's text to the server and shows the errors or the summary.
 * Inputs: none.
 * Outputs: none.
 */
async function importStory() {
  const message = document.getElementById('editor-msg');
  try {
    const done = await api('PUT', `/table/campaigns/${state.campaignId}/story`, document.getElementById('source').value, 'text/plain');
    const warnings = done.warnings.map(line => `<div>${esc(line)}</div>`).join('');
    message.innerHTML = `<div class="msg">Imported: ${esc(done.title)}. ${done.nodes} nodes, ${done.pictureSlots} picture slots, ${done.soundSlots} sound slots.${warnings ? '<div class="sec" style="margin-top:6px">WARNINGS</div>' + warnings : ''}</div>`;
    poll();
  } catch (error) {
    message.innerHTML = `<div class="msg"><b>${esc(error.message)}</b>${(error.details || []).map(line => `<div>${esc(line)}</div>`).join('')}</div>`;
  }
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
 * Outputs: the window's HTML.
 */
function win(title, inner) {
  return `<div class="win"><div class="tb"><i></i><span>${title}</span></div><div class="wb">${inner}</div></div>`;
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
  const response = await fetch(path, options);
  const text = await response.text();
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
