/**
 * The Keeper's CLOCK window: the campaign's game clock and the buttons that move it. keeper.js
 * draws the window and runs its buttons through the functions here, which use that page's state,
 * api, win and esc.
 *
 * Contents:
 * - renderClock: the CLOCK window
 * - clockAct: the action of every button whose name starts with clock-
 * - onClockKey: Enter in this file's fields
 */

/** Description: The steps of the clock's buttons, each with its label and its minutes. */
const CLOCK_STEPS = [['+1 MIN', 1], ['+10 MIN', 10], ['+30 MIN', 30], ['+1 H', 60], ['+6 H', 360]];

/** Description: The action that pressing Enter runs in each field of this file, by the field's id. */
const CLOCK_ENTER = { 'clock-day': 'clock-set', 'clock-time': 'clock-set' };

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
    + `<button class="${clock.onPhones ? 'primary' : 'quiet'}" data-act="clock-phones">${clock.onPhones ? 'ON' : 'OFF'}</button></div>`);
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
  const name = CLOCK_ENTER[event.target.id];
  if (name) act(name, {});
}
