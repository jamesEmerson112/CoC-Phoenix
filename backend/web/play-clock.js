/**
 * The game clock and the action timeline on the player's phone. play.js places what these
 * functions draw in the top block that never scrolls away.
 *
 * Contents:
 * - whenHtml: the line with the day and the time
 * - takeEncounter: takes the encounter out of a reply of the server
 * - tickEncounter: the YOUR ACTION banner and the next actors, with their running numbers
 * - phoneNow: what the encounter's clock shows at this moment
 */

/** Description: How often the running numbers are written, in milliseconds. */
const TICK_MS = 100;

/**
 * Description: The furthest the clock may be held to keep it from stepping back, in real
 * milliseconds. A larger difference is a correction from the server and is shown at once.
 */
const HOLD_MS = 1000;

/**
 * Description: The encounter as this phone counts it.
 * Fields:
 * - now: the encounter as the server last sent it, or null.
 * - timer: the interval that writes the running numbers, once it is started.
 * - run: which run of which encounter is being counted.
 * - offset: what the clock showed at zero on the browser's own timer, by the best reply so far.
 * - id, shown: the encounter being shown and the last time written for it.
 * - asked: the moment on the clock that the server was last asked about.
 */
const encounter = { now: null, timer: null, run: '', offset: 0, id: null, shown: 0, asked: '' };

/**
 * Description: Draws the day and the time on the game clock.
 * Inputs: none.
 * Outputs: the line's HTML, or an empty string while the Keeper hides the clock from the phones.
 */
function whenHtml() {
  const clock = state.snap.clock;
  return clock ? `<div class="when"><span>DAY ${clock.day}</span><b>${esc(clock.time)}</b></div>` : '';
}

/**
 * Description: Takes the encounter out of a reply and sets the count to it.
 * Inputs:
 * - snap: the server's reply.
 * Outputs: none. The reply no longer holds the encounter afterwards, so the running time does not
 * make the page redraw the whole sheet at every poll.
 * Constraints: a reply is always a little old when it arrives, so within one run the reply that
 * puts the clock furthest ahead is the truest one, and the count is kept to it.
 */
function takeEncounter(snap) {
  const next = snap.encounter || null;
  delete snap.encounter;
  encounter.now = next;
  if (!next) return;
  const run = `${next.id}/${next.runningSince}/${next.rate}`;
  const offset = next.nowMs - next.rate * performance.now();
  encounter.offset = encounter.run === run ? Math.max(encounter.offset, offset) : offset;
  encounter.run = run;
}

/**
 * Description: Draws the YOUR ACTION banner and the next few actors, and starts the timer that
 * does so again. It asks the server at once when the clock reaches a stop or this investigator's
 * action.
 * Inputs: none.
 * Outputs: none.
 * Constraints: only the server says that an action is due, because a hidden actor this phone knows
 * nothing about may stop the clock first.
 */
function tickEncounter() {
  if (!encounter.timer) encounter.timer = setInterval(tickEncounter, TICK_MS);
  const holder = document.getElementById('encounter');
  if (!holder) return;
  const live = encounter.now;
  let html = '';
  if (live) {
    const now = phoneNow(live);
    const seconds = ms => (Math.max(0, Math.round(ms / 100)) / 10).toFixed(1);
    const row = actor => {
      const wait = actor.due ? 'DUE' : actor.nextMs === null ? '' : seconds(actor.nextMs - now);
      return `<div class="${actor.due ? 'now' : ''}"><span>${esc(actor.name)}${actor.me ? ' · YOU' : ''}</span>`
        + `<span>${actor.speed === null ? '' : `SPEED ${actor.speed}`}</span><span>${wait}</span></div>`;
    };
    const mine = live.mine && !live.mine.due ? `YOU ACT IN ${seconds(live.mine.nextMs - now)}` : '';
    html = (live.mine && live.mine.due ? '<div class="yourturn">YOUR ACTION</div>' : '')
      + `<div class="nextup"><div><span>${live.running ? 'RUNNING' : 'STOPPED'}${mine ? ` · ${mine}` : ''}</span><span></span><span>${seconds(now)}</span></div>`
      + `${live.next.map(row).join('')}</div>`;
    const reached = [live.stopsAtMs, live.mine && !live.mine.due ? live.mine.nextMs : null]
      .find(moment => moment !== null && now >= moment);
    const asked = live.running && reached !== undefined ? `${live.id}/${reached}` : '';
    if (asked && asked !== encounter.asked) {
      encounter.asked = asked;
      poll();
    }
  }
  if (holder.dataset.drawn !== html) {
    holder.dataset.drawn = html;
    holder.innerHTML = html;
  }
}

/**
 * Description: Works out what the encounter's clock shows now, counting on from the server's
 * replies.
 * Inputs:
 * - live: the encounter as the server last sent it.
 * Outputs: the time in milliseconds. It does not step back when a reply arrives late, and it does
 * not pass a stop the server has announced.
 */
function phoneNow(live) {
  let now = live.nowMs;
  if (live.running) {
    now = Math.max(now, encounter.offset + live.rate * performance.now());
    const held = encounter.id === live.id && encounter.shown > now && encounter.shown - now < HOLD_MS * live.rate;
    if (held) now = encounter.shown;
    if (live.stopsAtMs !== null) now = Math.min(now, live.stopsAtMs);
  }
  encounter.id = live.id;
  encounter.shown = now;
  return now;
}
