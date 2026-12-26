/**
 * The Keeper's TIMELINE window: an encounter's clock, and its actors in the order they act.
 * keeper.js draws the window, and keeper-clock.js passes its buttons on to the functions here,
 * which use that page's state, api, poll, win and esc.
 *
 * Contents:
 * - renderTimeline, actorHtml, numbersHtml: the TIMELINE window
 * - timelineAct: the action of each of its buttons
 * - tickTimeline: the running numbers between two replies of the server
 * - encounterNow: what the encounter's clock shows at this moment
 * - secondsWords: milliseconds as seconds with one decimal
 */

/** Description: How often the running numbers are written, in milliseconds. */
const TICK_MS = 100;

/** Description: How long a first click on REMOVE or END waits for the second, in milliseconds. */
const TIMELINE_SURE_MS = 6000;

/**
 * Description: The furthest the clock may be held to keep it from stepping back, in real
 * milliseconds. A larger difference is a correction from the server and is shown at once.
 */
const HOLD_MS = 1000;

/** Description: The numbers of the settings, each with its field's id, its name on the server and its label. */
const TIMELINE_NUMBERS = [
  ['set-rate', 'runRate', 'RUN: SECONDS IN ONE REAL SECOND'],
  ['set-delay', 'delaySeconds', 'DELAY BUTTON, IN SECONDS'],
  ['set-k', 'actionK', 'K: SECONDS BETWEEN ACTIONS = K / SPEED'],
  ['set-slow', 'slowFactor', 'SLOW ACTION COSTS THIS MANY INTERVALS'],
  ['set-speed', 'defaultSpeed', 'SPEED OFFERED FOR A NEW ACTOR'],
  ['set-phones', 'phoneActors', 'NEXT ACTORS A PHONE LISTS'],
];

/**
 * Description: What the window remembers between two draws.
 * Fields:
 * - timer: the interval that writes the running numbers, once it is started.
 * - reply: the encounter object the count is based on, which is new after each changed reply.
 * - run: which run of which encounter is being counted.
 * - offset: what the clock showed at zero on the browser's own timer, by the best reply so far.
 * - encounter, shown: the encounter being shown and the last time written for it.
 * - asked: the due action the server was last asked about.
 * - sure, sureAt: what a first click asked to remove or end, and when.
 */
const timeline = {
  timer: null, reply: null, run: '', offset: 0, encounter: null, shown: 0, asked: '', sure: null, sureAt: 0,
};

/**
 * Description: Draws the encounter: its clock, its buttons, its actors and its numbers.
 * Inputs: none.
 * Outputs: the window's HTML. The running numbers are left empty for tickTimeline, so that the
 * window is redrawn only when something other than the time has changed.
 */
function renderTimeline() {
  const encounter = state.snap.encounter;
  const clock = state.snap.clock || {};
  if (!encounter) {
    return win('TIMELINE', '<div class="sub">No encounter is open. Starting one adds every investigator at the table. Each acts as often as their speed allows.</div>'
      + `<button class="btn primary" data-act="clock-start">START AN ENCOUNTER</button>${numbersHtml(clock)}`);
  }
  const actors = encounter.actors.map(actor => actorHtml(actor, clock)).join('');
  const waiting = encounter.waiting.map(seat =>
    `<button class="quiet" data-act="clock-seat" data-id="${seat.investigatorId}">ADD ${esc(seat.name.toUpperCase())}</button>`).join('');
  return win('TIMELINE',
    `<div class="gameclock"><span>${encounter.running ? 'RUNNING' : 'STOPPED'}</span><b id="enc-now"></b></div>`
    + '<div class="timebuttons"><button class="primary" data-act="clock-next">NEXT</button>'
    + (encounter.running
      ? '<button class="primary" data-act="clock-pause">PAUSE</button></div>'
      : '<button class="primary" data-act="clock-run">RUN</button></div>')
    + '<div class="row clockset"><span class="small grow">STOP WHEN AN ACTION COMES DUE</span>'
    + `<button class="${clock.pauseOnDue ? 'primary' : 'quiet'}" data-act="clock-stops">${clock.pauseOnDue ? 'ON' : 'OFF'}</button></div>`
    + `<div class="sec">WHO ACTS NEXT</div>${actors || '<div class="sub">Nobody is in the encounter.</div>'}`
    + '<div class="sec">ADD AN ACTOR</div><div class="row clockset"><input id="actor-name" class="grow" placeholder="NAME">'
    + `<input id="actor-speed" inputmode="numeric" title="SPEED" value="${clock.defaultSpeed}"><button data-act="clock-actor">ADD</button></div>`
    + '<div class="small" style="margin-top:4px">A new actor is hidden: the phones show it as ??? until you click HIDDEN.</div>'
    + (waiting ? `<div class="row clockset" style="flex-wrap:wrap">${waiting}</div>` : '')
    + numbersHtml(clock)
    + `<button class="btn quiet" data-act="clock-end">${isSure('end') ? 'CLICK AGAIN TO END IT' : 'END THE ENCOUNTER'}</button>`);
}

/**
 * Description: Draws one actor with its buttons.
 * Inputs:
 * - actor: the actor as the server sent it.
 * - clock: the campaign's clock, which holds the settings.
 * Outputs: the HTML. Only a due actor has the DONE and SLOW ACTION buttons.
 */
function actorHtml(actor, clock) {
  const id = `data-id="${actor.id}"`;
  const played = actor.due
    ? `<div class="row"><button class="primary grow" data-act="clock-done" ${id}>DONE</button><button class="grow" data-act="clock-slow" ${id}>SLOW ACTION</button></div>`
    : '';
  return `<div class="actor ${actor.due ? 'due' : ''}"><div class="l1"><b>${esc(actor.name)}</b><span data-next="${actor.nextMs}"></span></div>${played}`
    + `<div class="row"><span class="small">SPEED</span><input id="speed-${actor.id}" inputmode="numeric" value="${actor.speed}">`
    + `<button data-act="clock-speed" ${id}>SET</button><span class="small">EVERY ${secondsWords(actor.intervalMs)} S · ACTED ${actor.actions}</span></div>`
    + `<div class="row"><button data-act="clock-delay" ${id}>DELAY ${clock.delaySeconds} S</button>`
    + `<button class="${actor.hidden ? '' : 'quiet'}" data-act="clock-hide" ${id} title="Whether the phones show this actor as ???">${actor.hidden ? 'HIDDEN' : 'PHONES SEE IT'}</button>`
    + `<button class="quiet" data-act="clock-remove" ${id}>${isSure(actor.id) ? 'SURE?' : 'REMOVE'}</button></div></div>`;
}

/**
 * Description: Draws the timeline's stored numbers, each in a field.
 * Inputs:
 * - clock: the campaign's clock, which holds them.
 * Outputs: the HTML.
 */
function numbersHtml(clock) {
  const fields = TIMELINE_NUMBERS.map(([id, field, label]) =>
    `<label for="${id}">${label}</label><input id="${id}" inputmode="decimal" value="${clock[field]}">`).join('');
  return `<div class="sec">NUMBERS</div><div class="numbers">${fields}</div>`
    + '<div class="row clockset"><span class="grow"></span><button data-act="clock-numbers">SAVE THE NUMBERS</button></div>';
}

/**
 * Description: Runs the action of one of the window's buttons.
 * Inputs:
 * - name: the action's name, from the button's data-act.
 * - data: the button's other data attributes.
 * Outputs: none. A refused action throws the server's error, and the page shows its message.
 * Constraints: REMOVE and END each take a second click within TIMELINE_SURE_MS.
 */
async function timelineAct(name, data) {
  const base = `/table/campaigns/${state.campaignId}`;
  const actor = `${base}/encounter/actors/${data.id}`;
  const number = id => {
    const typed = document.getElementById(id).value.trim();
    if (!typed || !Number.isFinite(Number(typed))) throw new Error('Type a number in that field.');
    return Number(typed);
  };
  const whole = id => {
    if (!Number.isInteger(number(id))) throw new Error('A speed is a whole number.');
    return number(id);
  };
  if (name === 'clock-end' || name === 'clock-remove') {
    const what = name === 'clock-end' ? 'end' : data.id;
    const again = isSure(what);
    timeline.sure = again ? null : what;
    timeline.sureAt = Date.now();
    if (again) await api('DELETE', name === 'clock-end' ? `${base}/encounter` : actor);
    return;
  }
  timeline.sure = null;
  if (name === 'clock-start') {
    await api('POST', `${base}/encounter`);
  } else if (name === 'clock-next' || name === 'clock-run' || name === 'clock-pause') {
    await api('POST', `${base}/encounter/${name.slice(6)}`);
  } else if (name === 'clock-stops') {
    await api('PUT', `${base}/clock/settings`, { pauseOnDue: !state.snap.clock.pauseOnDue });
  } else if (name === 'clock-numbers') {
    const numbers = {};
    for (const [id, field] of TIMELINE_NUMBERS) numbers[field] = number(id);
    for (const field of ['actionK', 'defaultSpeed', 'phoneActors']) {
      if (!Number.isInteger(numbers[field])) throw new Error('K, the speed and the number of actors are whole numbers.');
    }
    await api('PUT', `${base}/clock/settings`, numbers);
    state.message = 'Numbers saved.';
  } else if (name === 'clock-actor') {
    const field = document.getElementById('actor-name');
    await api('POST', `${base}/encounter/actors`, { name: field.value, speed: whole('actor-speed') });
    field.value = '';
  } else if (name === 'clock-seat') {
    await api('POST', `${base}/encounter/actors`, { investigatorId: data.id });
  } else if (name === 'clock-done' || name === 'clock-slow') {
    await api('POST', `${actor}/done`, { slow: name === 'clock-slow' });
  } else if (name === 'clock-delay') {
    await api('POST', `${actor}/delay`, { seconds: state.snap.clock.delaySeconds });
  } else if (name === 'clock-speed') {
    await api('PATCH', actor, { speed: whole(`speed-${data.id}`) });
  } else if (name === 'clock-hide') {
    const shown = state.snap.encounter.actors.find(item => item.id === data.id);
    if (shown) await api('PATCH', actor, { hidden: !shown.hidden });
  }
}

/**
 * Description: Writes the encounter's time and each actor's seconds to go, and starts the timer
 * that does so again. It asks the server at once when an action comes due.
 * Inputs: none.
 * Outputs: none.
 * Constraints: render calls it straight after a redraw, so that the numbers are never seen empty.
 */
function tickTimeline() {
  if (!timeline.timer) timeline.timer = setInterval(tickTimeline, TICK_MS);
  const encounter = state.campaignId && state.snap && state.snap.encounter;
  if (!encounter) return;
  const now = encounterNow(encounter);
  const write = (element, text) => { if (element && element.textContent !== text) element.textContent = text; };
  write(document.getElementById('enc-now'), secondsWords(now));
  document.querySelectorAll('#w-timeline [data-next]').forEach(element => {
    const left = Number(element.dataset.next) - now;
    write(element, left <= 0 ? 'DUE' : `${secondsWords(left)} S`);
  });
  const reached = encounter.running && encounter.actors.find(actor => !actor.due && actor.nextMs <= now);
  const asked = reached ? `${reached.id}/${reached.nextMs}` : '';
  if (asked && asked !== timeline.asked) {
    timeline.asked = asked;
    poll();
  }
}

/**
 * Description: Works out what the encounter's clock shows now, counting on from the server's last
 * reply.
 * Inputs:
 * - encounter: the encounter as the server last sent it.
 * Outputs: the time in milliseconds.
 * Constraints: a reply is always a little old when it arrives, so within one run the reply that
 * puts the clock furthest ahead is the truest one, and the count is kept to it. That and the hold
 * keep the clock from stepping back when a reply arrives late. The clock also stops at the first
 * action by itself, as the server's does.
 */
function encounterNow(encounter) {
  const rate = state.snap.clock.runRate;
  const at = performance.now();
  if (timeline.reply !== encounter) {
    const run = `${encounter.id}/${encounter.runningSince}/${rate}`;
    const offset = encounter.nowMs - rate * at;
    timeline.offset = timeline.run === run ? Math.max(timeline.offset, offset) : offset;
    timeline.run = run;
    timeline.reply = encounter;
  }
  let now = encounter.nowMs;
  if (encounter.running) {
    now = Math.max(now, timeline.offset + rate * at);
    const held = timeline.encounter === encounter.id && timeline.shown > now && timeline.shown - now < HOLD_MS * rate;
    if (held) now = timeline.shown;
    if (state.snap.clock.pauseOnDue && encounter.actors.length) now = Math.min(now, encounter.actors[0].nextMs);
  }
  timeline.encounter = encounter.id;
  timeline.shown = now;
  return now;
}

/**
 * Description: Tells whether a button is waiting for its second click.
 * Inputs:
 * - what: the word end, or an actor's id.
 * Outputs: true within TIMELINE_SURE_MS of the first click.
 */
function isSure(what) {
  return timeline.sure === what && Date.now() - timeline.sureAt < TIMELINE_SURE_MS;
}

/**
 * Description: Writes milliseconds as seconds.
 * Inputs:
 * - ms: the time in milliseconds.
 * Outputs: text with one decimal, such as 12.3.
 */
function secondsWords(ms) {
  return (Math.round(ms / 100) / 10).toFixed(1);
}
