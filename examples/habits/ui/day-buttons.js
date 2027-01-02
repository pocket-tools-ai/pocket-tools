/**
 * Seven round buttons in a line, one for each of `days`:
 * `{ key, text, label, isOn, isFaint }`.
 */
export const dayButtons = ($h, days, onTap) => $h`
	<div class="day-buttons display-flex padding-horizontal-half">
		${days.map(({ key, text, label, isOn, isFaint }) => $h`
			<a href="#" role="button" class="link" key=${key} data-day=${key} aria-label=${label} aria-pressed=${String(isOn)} @click.prevent=${() => onTap(key)}>
				<span class=${`button button-round ${isOn ? 'button-fill' : isFaint ? '' : 'button-tonal'}`}>${text}</span>
			</a>`)}
	</div>`;
