/**
 * The Keeper's CLOCK window: the campaign's game clock, the buttons that move it, and the story's
 * timed events. keeper.js draws the window and runs its buttons through the functions here, which
 * use that page's state, api, win and esc.
 *
 * Contents:
 * - renderClock, eventsHtml: the CLOCK window and its timed events
 * - dueBadge: the taskbar's note that an event is due
 * - exitData, exitCost, moveVia: an action's time cost, and what a move tells the server about it
 * - spanWords: a length of time in short words
 * - clockAct: the action of every button whose name starts with clock-
 * - onClockKey: Enter in this file's fields
 */

/** Description: The steps of the clock's buttons, each with its label and its minutes. */
const CLOCK_STEPS = [['+1 MIN', 1], ['+10 MIN', 10], ['+30 MIN', 30], ['+1 H', 60], ['+6 H', 360]];

/** Description: The action that pressing Enter runs in each field of this file, by the field's id. */
const CLOCK_ENTER = { 'clock-day': 'clock-set', 'clock-time': 'clock-set', 'actor-name': 'clock-actor', 'actor-speed': 'clock-actor' };

document.addEventListener('keydown', onClockKey);

/**
 * Description: Draws the game clock, its buttons and the field that sets it.
 * Inputs: none.
 * Outputs: the window's HTML.
 */
function renderClock() {
  const clock = state.snap.clock;
  if (!clock) return win('CLOCK', '<div class="sub">The server sent no clock.</div>');
  const steps = CLOCK_STEPS.map(([label, minutes]) =>
    `<button data-act="clock-add" data-minutes="${minutes}">${label}</button>`).join('');
  return win('CLOCK',
    `<div class="gameclock"><span>DAY ${clock.day}</span><b>${esc(clock.time)}</b></div>`
    + `<div class="clocksteps">${steps}</div>`
    + '<div class="row clockset"><span class="small">DAY</span>'
    + `<input id="clock-day" inputmode="numeric" maxlength="4" value="${clock.day}">`
    + `<span class="small">TIME</span><input id="clock-time" class="grow" maxlength="5" value="${esc(clock.time)}">`
    + '<button data-act="clock-set">SET</button></div>'
    + '<div class="row clockset"><span class="small grow">THE PHONES SEE THE TIME</span>'
    + `<button class="${clock.onPhones ? 'primary' : 'quiet'}" data-act="clock-phones">${clock.onPhones ? 'ON' : 'OFF'}</button></div>`
    + eventsHtml(clock.events || []));
}

/**
 * Description: Draws the timed events: the due ones with their buttons, the coming ones with how
 * long until each, and the done ones with a way back.
 * Inputs:
 * - events: the events as the server sent them, soonest first.
 * Outputs: the HTML, which is empty when the story has no timed event.
 */
function eventsHtml(events) {
  const nodes = state.snap.story ? state.snap.story.nodes : [];
  const place = id => { const node = nodes.find(item => item.id === id); return node ? node.title : id; };
  const row = event => {
    const due = event.state === 'due';
    const done = event.state === 'gone' || event.state === 'dismissed';
    const when = `DAY ${event.day} · ${event.time}`;
    let wait = 'DUE NOW';
    if (due && event.inMinutes < 0) wait = `DUE ${spanWords(-event.inMinutes)} AGO`;
    if (event.state === 'coming') wait = `IN ${spanWords(event.inMinutes)}`;
    if (done) wait = event.state === 'gone' ? 'DONE' : 'DISMISSED';
    const key = `data-key="${esc(event.key)}"`;
    const buttons = due
      ? `<div class="row"><button class="grow" data-act="go" data-node="${esc(event.target)}" data-event="${esc(event.key)}">GO TO ${esc(place(event.target).toUpperCase())}</button>`
        + `<button data-act="clock-event" data-do="dismiss" ${key}>DISMISS</button></div>`
      : '';
    const back = done ? `<button class="quiet" data-act="clock-event" data-do="restore" ${key}>BRING BACK</button>` : '';
    return `<div class="timed ${due ? 'due' : ''} ${done ? 'done' : ''}"><div class="row"><span class="small grow">${when}</span><span class="small">${wait}</span>${back}</div>`
      + `<b>${esc(event.label)}</b>${event.remark && !done ? `<div class="sub">${esc(event.remark)}</div>` : ''}${buttons}</div>`;
  };
  const section = (label, list) => (list.length ? `<div class="sec">${label}</div>${list.map(row).join('')}` : '');
  const of = (...states) => events.filter(event => states.includes(event.state));
  return section('DUE', of('due')) + section('COMING', of('coming')) + section('DONE', of('gone', 'dismissed'));
}

/**
 * Description: Says in the taskbar that a timed event is due, so that it is seen while the CLOCK
 * window is folded or scrolled away.
 * Inputs: none.
 * Outputs: the HTML, which is empty when nothing is due.
 */
function dueBadge() {
  const due = ((state.snap.clock && state.snap.clock.events) || []).filter(event => event.state === 'due');
  return due.length ? `<span class="on">EVENT DUE · ${esc(due.map(event => event.label).join(', ').toUpperCase())}</span>` : '';
}

/**
 * Description: Marks an action's button with the action it is, when the action costs time.
 * Inputs:
 * - node: the node the action belongs to.
 * - exit: the action.
 * Outputs: the button's extra attributes, or an empty string.
 */
function exitData(node, exit) {
  return exit.costMinutes ? ` data-from="${esc(node.id)}" data-exit="${node.exits.indexOf(exit)}"` : '';
}

/**
 * Description: Says how much game time an action takes.
 * Inputs:
 * - exit: the action.
 * Outputs: the HTML, or an empty string for an action with no time cost.
 */
function exitCost(exit) {
  return exit.costMinutes ? ` · takes ${spanWords(exit.costMinutes).toLowerCase()}` : '';
}

/**
 * Description: Says what a clicked button's move means for the game clock.
 * Inputs:
 * - data: the button's data attributes.
 * Outputs: the action or the timed event as the server reads it. It is empty for any other move.
 */
function moveVia(data) {
  if (data.event) return { event: data.event };
  return data.exit ? { from: data.from, exit: Number(data.exit) } : {};
}

/**
 * Description: Runs the action of one of this file's buttons.
 * Inputs:
 * - name: the action's name, from the button's data-act.
 * - data: the button's other data attributes.
 * Outputs: none. A refused action throws the server's error, and the page shows its message.
 */
async function clockAct(name, data) {
  const base = `/table/campaigns/${state.campaignId}`;
  const typed = id => document.getElementById(id).value.trim();
  if (name === 'clock-add') {
    await api('POST', `${base}/clock/advance`, { minutes: Number(data.minutes) });
  } else if (name === 'clock-set') {
    const day = Number(typed('clock-day'));
    if (!Number.isInteger(day)) throw new Error('Type the day as a whole number.');
    await api('PUT', `${base}/clock`, { day, time: typed('clock-time') });
  } else if (name === 'clock-phones') {
    await api('PUT', `${base}/clock/settings`, { onPhones: !state.snap.clock.onPhones });
  } else if (name === 'clock-event') {
    await api('POST', `${base}/clock/events`, { key: data.key, action: data.do });
  } else {
    await timelineAct(name, data);
  }
}

/**
 * Description: Runs a field's action when Enter is pressed in it.
 * Inputs:
 * - event: the keydown event.
 * Outputs: none.
 */
function onClockKey(event) {
  if (event.key !== 'Enter' || event.isComposing) return;
  const id = event.target.id || '';
  if (CLOCK_ENTER[id]) act(CLOCK_ENTER[id], {});
  else if (id.startsWith('speed-')) act('clock-speed', { id: id.slice(6) });
}

/**
 * Description: Writes a length of time in short words.
 * Inputs:
 * - minutes: the length in minutes.
 * Outputs: text such as 1 H 30 MIN, with days for a length of a day or more.
 */
function spanWords(minutes) {
  const parts = [[Math.floor(minutes / 1440), 'D'], [Math.floor(minutes / 60) % 24, 'H'], [minutes % 60, 'MIN']]
    .filter(([count]) => count > 0)
    .map(([count, unit]) => `${count} ${unit}`);
  return parts.join(' ') || '0 MIN';
}
