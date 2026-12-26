/**
 * The game clock on the player's phone. play.js places what these functions draw in the top block
 * that never scrolls away.
 *
 * Contents:
 * - whenHtml: the line with the day and the time
 */

/**
 * Description: Draws the day and the time on the game clock.
 * Inputs: none.
 * Outputs: the line's HTML, or an empty string while the Keeper hides the clock from the phones.
 */
function whenHtml() {
  const clock = state.snap.clock;
  return clock ? `<div class="when"><span>DAY ${clock.day}</span><b>${esc(clock.time)}</b></div>` : '';
}
