/**
 * The player's phone view: join a campaign, then show the investigator's sheet, take rolls,
 * and show whatever the Keeper sends.
 *
 * Contents:
 * - start: reads the saved investigator and begins polling
 * - takeLinkCode, joinByLink: a join code that came in the page's address
 * - renderJoin, findCampaign, takeSeat, quickInvestigator, enterRoom, leaveRoom: the join
 *   screen and moving in and out of the room
 * - poll, render, renderTop, renderSheet, renderSkills, renderHistory, renderParty: the room
 * - renderClues: the clue file, which is everything this phone has been sent
 * - openRoll, sendRoll: the roll sheet
 * - noteArrivals, latestItem, dueItem, heldItems, readArrived: which of the Keeper's two items,
 *   public or private, arrived last and which is open
 * - renderShown: the overlay for what the Keeper shows
 * - renderHandout, itemHtml: an entry of the clue file opened again, and what an item looks like
 */

const SAVED_INVESTIGATOR = 'phoenix.investigator';
const SAVED_SEEN = 'phoenix.seenSeq';
const SAVED_SEEN_PRIVATE = 'phoenix.seenPrivateSeq';
const SAVED_ARRIVED = 'phoenix.arrived';
const POLL_MS = 2000;
const BADGE_MS = 6000;

const state = {
  investigatorId: localStorage.getItem(SAVED_INVESTIGATOR),
  tab: 'sheet',
  snap: null,
  drawn: '',
  search: '',
  moved: {},
  history: [],
  roll: null,
  openHandout: null,
  overlayDrawn: '',
  seenSeq: Number(localStorage.getItem(SAVED_SEEN) || 0),
  seenPrivateSeq: Number(localStorage.getItem(SAVED_SEEN_PRIVATE) || 0),
  arrived: readArrived(),
  join: { code: '', info: null, message: '' },
};

const app = document.getElementById('app');
const overlay = document.getElementById('overlay');

start();

/**
 * Description: Starts the page, on the join screen or in the room.
 * Inputs: none.
 * Outputs: none.
 */
function start() {
  const code = takeLinkCode();
  if (state.investigatorId) {
    poll();
  } else if (code) {
    joinByLink(code);
  } else {
    renderJoin();
  }
  setInterval(() => { if (state.investigatorId) poll(); }, POLL_MS);
}

/**
 * Description: Reads the join code from the page's address, as a scanned QR code opens it, and
 * removes it from the address bar.
 * Inputs: none. It reads `?code=`.
 * Outputs: the code, or an empty string when the address carries none.
 */
function takeLinkCode() {
  const code = (new URLSearchParams(location.search).get('code') || '').trim();
  if (code) history.replaceState(null, '', location.pathname);
  return code;
}

/**
 * Description: Draws the join screen with a code already filled in, and looks the campaign up.
 * Inputs:
 * - code: the join code from the page's address.
 * Outputs: none.
 */
function joinByLink(code) {
  state.join.code = code;
  renderJoin();
  findCampaign();
}

/**
 * Description: Draws the join screen: the code field, then the investigators to pick from.
 * Inputs: none.
 * Outputs: none.
 */
function renderJoin() {
  const join = state.join;
  let html = '<div class="top"><div class="bar"><span>PHOENIX/OS · MY INVESTIGATORS</span></div></div><div class="body">';
  html += win('JOIN A CAMPAIGN',
    '<div>Type the code your Keeper gave you.</div>'
    + `<input id="code" class="codebox" maxlength="8" autocomplete="off" autocapitalize="characters" value="${esc(join.code)}">`
    + '<div class="sub">Capitals or small letters both work.</div>'
    + '<button class="btn primary" id="find">FIND THE CAMPAIGN</button>'
    + (join.message ? `<div class="msg">${esc(join.message)}</div>` : ''));

  if (join.info) {
    let pick = '';
    for (const seat of join.info.seated) {
      pick += `<button class="card" data-seat="${seat.investigatorId}"><i class="dot on"></i><div><b>${esc(seat.name || 'Unnamed')}</b><span>${esc(seat.career || '')} · at the table already</span></div></button>`;
    }
    for (const character of join.info.available) {
      pick += `<button class="card" data-character="${character.characterId}"><i class="dot"></i><div><b>${esc(character.name || 'Unnamed')}</b><span>${esc(character.career || '')}</span></div></button>`;
    }
    if (!pick) pick = '<div class="sub">No finished investigator yet. Make a quick one below.</div>';
    html += win('PICK AN INVESTIGATOR · ' + esc(join.info.campaignName.toUpperCase()), pick);
    html += win('QUICK INVESTIGATOR',
      '<div class="sub">The server rolls everything and picks four hobbies.</div>'
      + '<input id="q-name" class="search" placeholder="NAME" style="margin:8px 0 6px">'
      + '<input id="q-pronouns" class="search" placeholder="PRONOUNS" style="margin-bottom:6px">'
      + `<select id="q-career" class="search" style="margin-bottom:0">${join.careers.map(c => `<option value="${c.id}">${esc(c.name)}</option>`).join('')}</select>`
      + '<button class="btn" id="q-make">MAKE AND JOIN</button>');
  }
  app.innerHTML = html + '</div>';
  overlay.innerHTML = '';
  state.overlayDrawn = '';

  document.getElementById('find').onclick = findCampaign;
  document.getElementById('code').onkeydown = event => { if (event.key === 'Enter') findCampaign(); };
  app.querySelectorAll('[data-seat]').forEach(button => { button.onclick = () => enterRoom(button.dataset.seat); });
  app.querySelectorAll('[data-character]').forEach(button => { button.onclick = () => takeSeat(button.dataset.character); });
  const make = document.getElementById('q-make');
  if (make) make.onclick = quickInvestigator;
}

/**
 * Description: Looks up the typed join code and loads the investigators to pick from.
 * Inputs: none. It reads the code field.
 * Outputs: none. It redraws the join screen.
 */
async function findCampaign() {
  const join = state.join;
  join.code = document.getElementById('code').value.trim();
  join.info = null;
  if (!join.code) { join.message = 'Type the code first.'; return renderJoin(); }
  try {
    join.info = await api('GET', `/table/join/${encodeURIComponent(join.code)}`);
    const careers = await api('GET', '/content/careers');
    join.careers = careers.filter(career => career.choiceSlots.length === 0);
    join.message = '';
  } catch (error) {
    join.message = error.status === 404 ? 'No campaign has that code.' : error.message;
  }
  renderJoin();
}

/**
 * Description: Seats a finished character at the campaign's table and enters the room.
 * Inputs:
 * - characterId: the finalized character to seat.
 * Outputs: none.
 */
async function takeSeat(characterId) {
  try {
    const seat = await api('POST', `/table/join/${encodeURIComponent(state.join.code)}`, { characterId });
    enterRoom(seat.investigatorId);
  } catch (error) {
    state.join.message = error.message;
    renderJoin();
  }
}

/**
 * Description: Makes an investigator through the signup routes with server dice and four
 * random hobbies, then seats them.
 * Inputs: none. It reads the quick investigator form.
 * Outputs: none.
 */
async function quickInvestigator() {
  const name = document.getElementById('q-name').value.trim();
  const pronouns = document.getElementById('q-pronouns').value.trim();
  const careerId = document.getElementById('q-career').value;
  if (!name) { state.join.message = 'The investigator needs a name.'; return renderJoin(); }
  try {
    const hobbies = await api('GET', '/content/hobbies');
    const hobbyIds = shuffled(hobbies.map(hobby => hobby.id)).slice(0, 4);
    const draft = await api('POST', '/characters');
    await api('PATCH', `/characters/${draft.id}`, { name, pronouns: pronouns || null, ageBand: 'prime', careerId, hobbyIds });
    for (const ceremony of ['characteristics', 'edu_checks', 'luck']) {
      await api('POST', `/characters/${draft.id}/roll`, { ceremony });
    }
    await api('POST', `/characters/${draft.id}/finalize`);
    await takeSeat(draft.id);
  } catch (error) {
    state.join.message = error.message + (error.details ? ' ' + error.details.join(', ') : '');
    renderJoin();
  }
}

/**
 * Description: Remembers the investigator on this phone and opens the room.
 * Inputs:
 * - investigatorId: the seat this phone plays.
 * Outputs: none.
 */
function enterRoom(investigatorId) {
  state.investigatorId = investigatorId;
  localStorage.setItem(SAVED_INVESTIGATOR, investigatorId);
  forgetSeen();
  state.drawn = '';
  poll();
}

/**
 * Description: Forgets the investigator on this phone and returns to the join screen.
 * Inputs: none.
 * Outputs: none.
 */
function leaveRoom() {
  localStorage.removeItem(SAVED_INVESTIGATOR);
  forgetSeen();
  state.investigatorId = null;
  state.snap = null;
  state.history = [];
  state.search = '';
  state.tab = 'sheet';
  state.join = { code: '', info: null, message: '' };
  renderJoin();
}

/**
 * Description: Forgets which of the Keeper's handouts this phone has closed or has open. The count
 * belongs to one seat at one table, so it starts again whenever the seat changes.
 * Inputs: none.
 * Outputs: none.
 */
function forgetSeen() {
  state.seenSeq = 0;
  state.seenPrivateSeq = 0;
  state.arrived = { shownSeq: 0, privateSeq: 0, last: 'public' };
  state.openHandout = null;
  localStorage.removeItem(SAVED_SEEN);
  localStorage.removeItem(SAVED_SEEN_PRIVATE);
  localStorage.removeItem(SAVED_ARRIVED);
}

/**
 * Description: Fetches the room and redraws when something changed.
 * Inputs: none.
 * Outputs: none.
 * Constraints: a reply for a seat this phone has left is dropped, so that its private item is
 * never drawn for the next seat.
 */
async function poll() {
  const seat = state.investigatorId;
  let snap;
  try {
    snap = await api('GET', `/table/play/${seat}`);
  } catch (error) {
    if (error.status === 404 && seat === state.investigatorId) leaveRoom();
    return;
  }
  if (seat !== state.investigatorId) return;
  takeEncounter(snap);
  const before = state.snap ? state.snap.me : null;
  if (before) {
    for (const field of ['hp', 'sanity', 'luck', 'mp']) {
      const delta = snap.me[field] - before[field];
      if (delta !== 0) state.moved[field] = { delta, until: Date.now() + BADGE_MS };
    }
  }
  state.snap = snap;
  noteArrivals();
  render();
}

/**
 * Description: Draws the room for the current tab, and the overlay on top of it.
 * Inputs: none.
 * Outputs: none. It skips the work when nothing it shows has changed. A redraw keeps how far the
 * page was scrolled.
 */
function render() {
  if (!state.snap) return;
  const now = Date.now();
  for (const field of Object.keys(state.moved)) {
    if (state.moved[field].until < now) delete state.moved[field];
  }
  const key = JSON.stringify([state.snap, state.tab, state.moved, state.history.length, state.search]);
  if (key !== state.drawn) {
    state.drawn = key;
    const tabs = ['sheet', 'skills', 'history', 'clues', 'party'];
    const body = { sheet: renderSheet, skills: renderSkills, history: renderHistory, clues: renderClues, party: renderParty }[state.tab]();
    const typing = document.activeElement && document.activeElement.id === 'search';
    const scrolled = window.scrollY;
    app.innerHTML = renderTop() + `<div class="body">${body}</div>`
      + `<div class="tabs"><div>${tabs.map(tab => `<button data-tab="${tab}" class="${tab === state.tab ? 'on' : ''}">${tab.toUpperCase()}</button>`).join('')}</div></div>`;
    wireRoom();
    window.scrollTo(0, scrolled);
    if (typing) {
      const search = document.getElementById('search');
      search.focus();
      search.setSelectionRange(search.value.length, search.value.length);
    }
  }
  tickEncounter();
  renderOverlay();
}

/**
 * Description: Draws the header line and the strip of four numbers that never scrolls away.
 * Inputs: none.
 * Outputs: the HTML of the top block.
 */
function renderTop() {
  const me = state.snap.me;
  const derived = me.sheet.derived;
  const cell = (field, label, value, max) => {
    const moved = state.moved[field];
    const badge = moved ? `<span class="moved">${moved.delta > 0 ? '+' : '−'}${Math.abs(moved.delta)}</span>` : '';
    return `<div><small>${label}</small><b>${value}</b>${max === null ? '' : `<i> /${max}</i>`}${badge}</div>`;
  };
  const latest = latestItem();
  const again = latest && latest.seq <= latest.seen
    ? '<button id="again" style="padding:0 6px;font-size:11px">FROM THE KEEPER</button>' : `<span>${esc(firstName(me.name))}</span>`;
  return '<div class="top">'
    + `<div class="bar"><span>PHOENIX/OS · ${esc(state.snap.campaignName.toUpperCase())}</span>${again}</div>`
    + '<div class="strip">'
    + cell('hp', 'HP', me.hp, derived.hitPoints)
    + cell('sanity', 'SANITY', me.sanity, 99)
    + cell('luck', 'LUCK', me.luck, null)
    + cell('mp', 'MP', me.mp, derived.magicPoints)
    + `</div>${whenHtml()}<div id="encounter"></div></div>`;
}

/**
 * Description: Draws the Sheet tab: the investigator record's windows stacked in one column.
 * Inputs: none.
 * Outputs: the HTML of the tab.
 */
function renderSheet() {
  const me = state.snap.me;
  const sheet = me.sheet;
  const derived = sheet.derived;
  const credit = sheet.skills.find(skill => /credit rating/i.test(skill.name));
  const dodge = sheet.skills.find(skill => /^dodge$/i.test(skill.name));
  const wounded = me.hp <= Math.floor(derived.hitPoints / 2) && me.hp < derived.hitPoints;

  const identity = `<h3>${esc((sheet.name || 'Unnamed').toUpperCase())}</h3>`
    + `<div class="sub">${esc([sheet.pronouns, sheet.age ? 'AGE ' + sheet.age.age : ''].filter(Boolean).join(' · '))}</div>`
    + `<div class="sub">${esc(sheet.career ? sheet.career.name.toUpperCase() : '')}</div>`
    + (credit ? `<div class="sub">CREDIT RATING ${credit.value}</div>` : '')
    + (me.hp === 0 ? '<span class="pill">DOWN</span>' : wounded ? '<span class="pill">BADLY HURT</span>' : '');

  const characteristics = sheet.characteristics.map(entry =>
    `<button class="rc" data-roll="${esc(entry.name)}"><span>${esc(entry.name.toUpperCase())}</span><div><b>${entry.value}</b><span class="hf"><span>half ${entry.half}</span><span>fifth ${entry.fifth}</span></span></div></button>`).join('');

  const best = sheet.skills.filter(skill => skill.value > skill.base && !/credit rating/i.test(skill.name))
    .sort((a, b) => b.value - a.value).slice(0, 6);

  return '<div class="pair">' + win('IDENTITY', identity) + win('PORTRAIT', me.portrait
      ? `<img class="port" src="/table/pictures/${me.portrait.pictureId}/file?v=${me.portrait.version}" alt="">`
      : '<div class="port dither"></div>') + '</div>'
    + win('CHARACTERISTICS · TAP TO ROLL', `<div class="cgrid">${characteristics}</div>`)
    + win('HP · MP · MOVEMENT',
      `<div class="sub">HP · NOW ${me.hp} · MAX ${derived.hitPoints} · MAJOR WOUND AT ${Math.ceil(derived.hitPoints / 2)}</div>${track(derived.hitPoints, me.hp)}`
      + `<div class="sub" style="margin-top:9px">MP · NOW ${me.mp} · MAX ${derived.magicPoints}</div>${track(derived.magicPoints, me.mp)}`
      + `<div class="dgrid"><div><span>MOV</span><b>${derived.moveRate}</b></div><div><span>BUILD</span><b>${derived.build}</b></div>`
      + `<div><span>DB</span><b>${esc(String(derived.damageBonus))}</b></div><div><span>DODGE</span><b>${dodge ? dodge.value : derived.dodgeBase}</b></div></div>`)
    + win('BEST SKILLS · TAP TO ROLL', skillHead() + best.map(skillRow).join(''))
    + win(`SANITY · NOW ${me.sanity} · MAX 99`, grid100(me.sanity) + '<button class="btn" data-roll="Sanity">SANITY ROLL</button>')
    + win(`LUCK · NOW ${me.luck}`, grid100(me.luck) + '<button class="btn" data-roll="Luck">LUCK ROLL</button>')
    + win('HOBBIES', `<div class="sub">${esc((sheet.hobbies || []).map(hobby => hobby.name).join(', '))}</div>`);
}

/**
 * Description: Draws the Skills tab: a search box and every skill, trained ones first.
 * Inputs: none.
 * Outputs: the HTML of the tab.
 */
function renderSkills() {
  const wanted = state.search.toLowerCase();
  const skills = state.snap.me.sheet.skills.filter(skill => skill.name.toLowerCase().includes(wanted));
  const trained = skills.filter(skill => skill.value > skill.base).sort((a, b) => a.name.localeCompare(b.name));
  const others = skills.filter(skill => skill.value <= skill.base).sort((a, b) => a.name.localeCompare(b.name));
  return `<input id="search" class="search" placeholder="SEARCH SKILLS" value="${esc(state.search)}">`
    + win(`SKILLS · ${skills.length} · TAP A ROW TO ROLL`,
      '<div class="sub" style="margin-bottom:6px">Trained skills come first, inverted.</div>'
      + skillHead() + trained.concat(others).map(skillRow).join(''));
}

/**
 * Description: Draws the History tab: the rolls made on this phone since it opened the room.
 * Inputs: none.
 * Outputs: the HTML of the tab.
 */
function renderHistory() {
  const lines = state.history.map(roll =>
    `<div class="ev">${esc(roll.subject)} (${roll.difficulty}): rolled ${roll.rolled} against ${roll.grade.target}<small>${esc(levelWords(roll.grade))}</small></div>`).join('');
  return win('HISTORY · THIS SESSION', lines || '<div class="sub">No rolls yet. Tap a skill or a characteristic to roll.</div>');
}

/**
 * Description: Draws the Clues tab: everything the Keeper has sent to this phone, newest first.
 * Inputs: none.
 * Outputs: the HTML of the tab.
 */
function renderClues() {
  const when = at => new Date(at).toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  const card = entry => {
    let what = entry.text === entry.title ? '' : entry.text;
    if (entry.kind === 'picture') what = entry.gone ? 'The picture is no longer there.' : 'Picture';
    return `<button class="card handout" data-handout="${esc(entry.id)}"><div><b>${esc(entry.title)}</b>`
      + (what ? `<span class="peek">${esc(what.slice(0, 160))}</span>` : '')
      + `<span>${esc(when(entry.at))}</span>${entry.private ? ' <span class="inv">ONLY YOU HAVE SEEN THIS</span>' : ''}</div></button>`;
  };
  const cards = state.snap.handouts.map(card).join('');
  return win(`CLUES · ${state.snap.handouts.length} · TAP TO OPEN`,
    cards || '<div class="sub">Nothing yet. Whatever the Keeper sends to this phone is kept here.</div>');
}

/**
 * Description: Draws the Party tab: the other investigators, and the way off this table.
 * Inputs: none.
 * Outputs: the HTML of the tab.
 */
function renderParty() {
  const cards = state.snap.party.map(member =>
    `<div class="card"><i class="dot ${member.online ? 'on' : ''}"></i><div><b>${esc(member.name)}</b><span>${esc(member.career || '')} · ${member.online ? 'connected' : 'away'}</span></div></div>`).join('');
  return win('PARTY', cards || '<div class="sub">Nobody else has joined yet.</div>')
    + '<button class="btn quiet" id="leave">USE ANOTHER INVESTIGATOR ON THIS PHONE</button>';
}

/**
 * Description: Connects the buttons of the room after it is drawn.
 * Inputs: none.
 * Outputs: none.
 */
function wireRoom() {
  app.querySelectorAll('[data-tab]').forEach(button => {
    button.onclick = () => { state.tab = button.dataset.tab; window.scrollTo(0, 0); render(); };
  });
  app.querySelectorAll('[data-roll]').forEach(button => { button.onclick = () => openRoll(button.dataset.roll); });
  app.querySelectorAll('[data-handout]').forEach(button => {
    button.onclick = () => { state.openHandout = button.dataset.handout; renderOverlay(); };
  });
  const search = document.getElementById('search');
  if (search) search.oninput = () => { state.search = search.value; render(); };
  const leave = document.getElementById('leave');
  if (leave) leave.onclick = leaveRoom;
  const again = document.getElementById('again');
  if (again) {
    again.onclick = () => {
      if (latestItem().isPrivate) state.seenPrivateSeq = 0;
      else state.seenSeq = 0;
      renderOverlay();
    };
  }
}

/**
 * Description: Opens the roll sheet for a skill, a characteristic, Luck or Sanity.
 * Inputs:
 * - subject: the name to roll against.
 * Outputs: none.
 */
function openRoll(subject) {
  const me = state.snap.me;
  const entry = me.sheet.skills.concat(me.sheet.characteristics).find(item => item.name === subject);
  const value = subject === 'Luck' ? me.luck : subject === 'Sanity' ? me.sanity : entry.value;
  state.roll = { subject, value, difficulty: 'regular', typed: '', result: null, message: '' };
  renderOverlay();
}

/**
 * Description: Sends the open roll to the server and shows the graded result.
 * Inputs:
 * - serverRolls: true to let the server roll the dice.
 * Outputs: none.
 */
async function sendRoll(serverRolls) {
  const roll = state.roll;
  const typed = Number(document.getElementById('rolled').value);
  if (!serverRolls && !(typed >= 1 && typed <= 100)) {
    roll.message = 'Type what your dice show, from 1 to 100.';
    return renderOverlay();
  }
  try {
    const body = { subject: roll.subject, difficulty: roll.difficulty };
    if (!serverRolls) body.rolled = typed;
    roll.result = await api('POST', `/table/play/${state.investigatorId}/rolls`, body);
    state.history.unshift(roll.result);
  } catch (error) {
    roll.message = error.message;
  }
  renderOverlay();
}

/**
 * Description: Draws whichever overlay is due: the roll sheet first, then the entry of the clue
 * file the player opened, then what the Keeper shows, or nothing. Something the Keeper sends
 * while an entry is open waits until the player closes the entry.
 * Inputs: none.
 * Outputs: none. It skips the work when the overlay already shows the same thing, so a poll
 * never replaces a button under the player's finger.
 */
function renderOverlay() {
  const roll = state.roll;
  const entry = state.snap && state.snap.handouts.find(item => item.id === state.openHandout);
  const due = dueItem();
  let key = '';
  if (roll) key = JSON.stringify([roll.subject, roll.difficulty, roll.result, roll.message]);
  else if (entry) key = `handout ${entry.id} ${Boolean(entry.gone)}`;
  else if (due) key = `shown ${due.isPrivate ? 'private' : 'public'} ${due.seq}`;
  if (key === state.overlayDrawn) return;
  state.overlayDrawn = key;
  if (roll) return renderRoll();
  if (entry) return renderHandout(entry);
  if (due) return renderShown(due);
  overlay.innerHTML = '';
}

/**
 * Description: Draws the roll sheet, or the result once the roll is graded.
 * Inputs: none.
 * Outputs: none.
 */
function renderRoll() {
  const roll = state.roll;
  let inner;
  if (roll.result) {
    const grade = roll.result.grade;
    inner = `<div>${cap(roll.result.difficulty)} difficulty · ${roll.result.serverRolled ? 'the server rolled' : 'you rolled'} ${roll.result.rolled}</div>`
      + `<div class="big"><span class="inv">${grade.passed ? 'PASSED' : 'FAILED'}</span></div>`
      + `<div style="margin-top:6px">${esc(levelWords(grade))} This roll needed ${grade.target} or less.</div>`
      + '<button class="btn primary" id="close-roll">DONE</button>';
  } else {
    const value = roll.value;
    inner = '<div>Roll your dice, then type what they show.</div>'
      + `<div class="targets"><div><b>${value}</b><small>REGULAR</small></div><div><b>${Math.floor(value / 2)}</b><small>HARD</small></div><div><b>${Math.floor(value / 5)}</b><small>EXTREME</small></div></div>`
      + `<div class="seg">${['regular', 'hard', 'extreme'].map(level => `<button data-level="${level}" class="${level === roll.difficulty ? 'on' : ''}">${level.toUpperCase()}</button>`).join('')}</div>`
      + `<div class="num"><input id="rolled" inputmode="numeric" maxlength="3" value="${esc(roll.typed)}"><button id="server-roll">ROLL<br>FOR ME</button></div>`
      + (roll.message ? `<div class="msg">${esc(roll.message)}</div>` : '')
      + '<button class="btn primary" id="confirm">CONFIRM</button>'
      + '<button class="btn quiet" id="close-roll">CANCEL</button>';
  }
  overlay.innerHTML = `<div class="dim"><div class="panel"><div class="tb"><i></i><span>DICE · ${esc(roll.subject.toUpperCase())}</span></div><div class="wb">${inner}</div></div></div>`;

  document.getElementById('close-roll').onclick = () => { state.roll = null; renderOverlay(); };
  if (roll.result) return;
  const field = document.getElementById('rolled');
  field.oninput = () => { roll.typed = field.value; };
  field.focus();
  overlay.querySelectorAll('[data-level]').forEach(button => {
    button.onclick = () => { roll.difficulty = button.dataset.level; renderOverlay(); };
  });
  document.getElementById('confirm').onclick = () => sendRoll(false);
  document.getElementById('server-roll').onclick = () => sendRoll(true);
}

/**
 * Description: Notes which of the two items, public or private, arrived last, and keeps it on
 * this phone, so that a reload does not forget it.
 * Inputs: none. It reads the room as the server last sent it.
 * Outputs: none.
 * Constraints: the two items are counted apart, so when both are new in one reply the phone
 * cannot tell their order. The private one then counts as the last.
 */
function noteArrivals() {
  const snap = state.snap;
  const before = state.arrived;
  if (snap.shownSeq === before.shownSeq && snap.privateShownSeq === before.privateSeq) return;
  let last = before.last;
  if (snap.shown && snap.shownSeq > before.shownSeq) last = 'public';
  if (snap.privateShown && snap.privateShownSeq > before.privateSeq) last = 'private';
  state.arrived = { shownSeq: snap.shownSeq, privateSeq: snap.privateShownSeq, last };
  localStorage.setItem(SAVED_ARRIVED, JSON.stringify(state.arrived));
}

/**
 * Description: Finds the item that the FROM THE KEEPER button reopens.
 * Inputs: none.
 * Outputs: the entry from heldItems that arrived last, or undefined when the phone holds none.
 */
function latestItem() {
  return heldItems()[0];
}

/**
 * Description: Finds the item that should be open over the sheet now. With two items not closed
 * yet, the later one opens first, and closing it opens the other.
 * Inputs: none.
 * Outputs: the entry from heldItems, or undefined when the player has closed them all.
 */
function dueItem() {
  return heldItems().find(held => held.seq > held.seen);
}

/**
 * Description: Lists the Keeper's items this phone holds, the one that arrived last first.
 * Inputs: none.
 * Outputs: up to two entries, each with the item, its sequence number (seq), the last number
 * the player closed (seen), and whether only this phone has it (isPrivate).
 */
function heldItems() {
  const snap = state.snap;
  if (!snap) return [];
  const everyone = { item: snap.shown, seq: snap.shownSeq, seen: state.seenSeq, isPrivate: false };
  const mine = { item: snap.privateShown, seq: snap.privateShownSeq, seen: state.seenPrivateSeq, isPrivate: true };
  const ordered = state.arrived.last === 'private' ? [mine, everyone] : [everyone, mine];
  return ordered.filter(held => held.item);
}

/**
 * Description: Reads which item arrived last, as this phone remembers it.
 * Inputs: none.
 * Outputs: the last sequence number that arrived for the public and for the private item, and
 * which of the two arrived last.
 */
function readArrived() {
  try {
    const saved = JSON.parse(localStorage.getItem(SAVED_ARRIVED));
    if (saved) return saved;
  } catch (ignored) {
    localStorage.removeItem(SAVED_ARRIVED);
  }
  return { shownSeq: 0, privateSeq: 0, last: 'public' };
}

/**
 * Description: Draws what the Keeper is showing: read-aloud text or a picture. An item that
 * only this phone has says so.
 * Inputs:
 * - due: the entry to draw, from dueItem.
 * Outputs: none.
 */
function renderShown(due) {
  const shown = due.item;
  const seq = due.seq;
  const only = due.isPrivate ? '<div class="only"><span class="inv">ONLY YOU CAN SEE THIS</span></div>' : '';
  const inner = itemHtml(shown, seq);
  overlay.innerHTML = `<div class="dim middle"><div class="panel"><div class="tb"><i></i><span>FROM THE KEEPER</span></div><div class="wb">${only}${inner}<button class="btn primary" id="close-shown">CLOSE</button></div></div></div>`;
  document.getElementById('close-shown').onclick = () => {
    if (due.isPrivate) state.seenPrivateSeq = seq;
    else state.seenSeq = seq;
    localStorage.setItem(due.isPrivate ? SAVED_SEEN_PRIVATE : SAVED_SEEN, String(seq));
    state.drawn = '';
    render();
  };
}

/**
 * Description: Opens an entry of the clue file again, looking as it did when it arrived. A title
 * the server made for the list is left out, because the item arrived without one.
 * Inputs:
 * - entry: the entry, from the room's handouts.
 * Outputs: none.
 */
function renderHandout(entry) {
  const only = entry.private ? '<div class="only"><span class="inv">ONLY YOU CAN SEE THIS</span></div>' : '';
  const item = entry.named ? entry : Object.assign({}, entry, { title: '' });
  overlay.innerHTML = `<div class="dim middle"><div class="panel"><div class="tb"><i></i><span>FROM THE KEEPER</span></div><div class="wb">${only}${itemHtml(item, entry.id)}<button class="btn primary" id="close-handout">CLOSE</button></div></div></div>`;
  document.getElementById('close-handout').onclick = () => {
    state.openHandout = null;
    renderOverlay();
  };
}

/**
 * Description: Draws a text or a picture from the Keeper, for the overlay.
 * Inputs:
 * - item: the item, with its kind, its title, and its text or its picture.
 * - version: a mark that makes the browser load the picture afresh for each item.
 * Outputs: the item's HTML. A text that only repeats its title is drawn once.
 */
function itemHtml(item, version) {
  if (item.kind === 'picture') {
    return `<div class="small">${esc((item.slotKind || 'picture').toUpperCase())}</div><h3>${esc(item.title)}</h3>`
      + (item.gone
        ? '<div class="msg">The picture is no longer there.</div>'
        : `<img class="shown-pic" src="/table/pictures/${item.pictureId}/file?seq=${version}" alt="${esc(item.title)}">`);
  }
  return (item.title && item.title !== item.text ? `<h3>${esc(item.title)}</h3>` : '') + `<div class="ra pre">${esc(item.text)}</div>`;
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
 * Description: Draws a row of cells from 0 to a maximum with the current value marked.
 * Inputs:
 * - max: the highest cell.
 * - now: the cell to mark.
 * Outputs: the track's HTML.
 */
function track(max, now) {
  let cells = '';
  for (let value = 0; value <= max; value += 1) {
    cells += `<span class="${value === now ? 'on' : ''}">${value}</span>`;
  }
  return `<div class="track">${cells}</div>`;
}

/**
 * Description: Draws the ten-by-ten grid from 00 to 99 with the current value marked.
 * Inputs:
 * - now: the cell to mark.
 * Outputs: the grid's HTML.
 */
function grid100(now) {
  let cells = '';
  for (let value = 0; value < 100; value += 1) {
    cells += `<span class="${value === now ? 'on' : ''}">${String(value).padStart(2, '0')}</span>`;
  }
  return `<div class="tg">${cells}</div>`;
}

/**
 * Description: Draws the column headings of a skill table.
 * Inputs: none.
 * Outputs: the heading row's HTML.
 */
function skillHead() {
  return '<div class="skr hd2"><span>SKILL</span><span>BASE</span><span>%</span><span>1/2</span><span>1/5</span></div>';
}

/**
 * Description: Draws one skill as a row that opens the roll sheet.
 * Inputs:
 * - skill: a skill from the sheet.
 * Outputs: the row's HTML.
 */
function skillRow(skill) {
  return `<button class="skr ${skill.value > skill.base ? 'on' : ''}" data-roll="${esc(skill.name)}"><span>${esc(skill.name)}</span><span>${skill.base}</span><span>${skill.value}</span><span>${skill.half}</span><span>${skill.fifth}</span></button>`;
}

/**
 * Description: Says a grade in plain words.
 * Inputs:
 * - grade: the grade from the server.
 * Outputs: one sentence naming the level.
 */
function levelWords(grade) {
  return {
    critical: 'A critical success.',
    extreme: 'An extreme success.',
    hard: 'A hard success.',
    regular: 'A regular success.',
    failure: 'A failure.',
    fumble: 'A fumble.',
  }[grade.level];
}

/**
 * Description: Calls the server and reads its JSON reply.
 * Inputs:
 * - method: the HTTP method.
 * - path: the path on this server.
 * - body: an object to send as JSON, or nothing.
 * Outputs: the parsed reply. A failed call throws an Error with status, message and details.
 */
async function api(method, path, body) {
  const options = { method, headers: {} };
  if (body !== undefined) {
    options.headers['content-type'] = 'application/json';
    options.body = JSON.stringify(body);
  }
  const response = await fetch(path, options);
  const text = await response.text();
  const data = text ? JSON.parse(text) : null;
  if (!response.ok) {
    const error = new Error(data && data.error ? data.error.message : `The server said ${response.status}.`);
    error.status = response.status;
    error.details = data && data.error ? data.error.details : null;
    throw error;
  }
  return data;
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

/**
 * Description: Gives the first word of a name, for the narrow header line.
 * Inputs:
 * - name: the investigator's name.
 * Outputs: the first word in lower case.
 */
function firstName(name) {
  return String(name || '').split(' ')[0].toLowerCase();
}

/**
 * Description: Puts a capital on the first letter of a word.
 * Inputs:
 * - word: the word.
 * Outputs: the word with its first letter in upper case.
 */
function cap(word) {
  return word.charAt(0).toUpperCase() + word.slice(1);
}

/**
 * Description: Returns a copy of a list in random order.
 * Inputs:
 * - list: the list to shuffle.
 * Outputs: a new list with the same items.
 */
function shuffled(list) {
  const copy = list.slice();
  for (let index = copy.length - 1; index > 0; index -= 1) {
    const other = Math.floor(Math.random() * (index + 1));
    [copy[index], copy[other]] = [copy[other], copy[index]];
  }
  return copy;
}
