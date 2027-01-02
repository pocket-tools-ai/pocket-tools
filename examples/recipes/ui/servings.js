const MOST = 100;

export const servingsRow = ($h, servings, onChange) => $h`
	<li>
		<div class="item-content">
			<div class="item-inner">
				<div class="item-title">Persones</div>
				<div class="item-after">
					<div class="stepper stepper-large stepper-round">
						<a href="#" class=${`stepper-button-minus ${servings > 1 ? '' : 'disabled'}`} aria-label="Una persona menys" @click.prevent=${() => onChange(servings - 1)}></a>
						<div class="stepper-value servings">${servings}</div>
						<a href="#" class=${`stepper-button-plus ${servings < MOST ? '' : 'disabled'}`} aria-label="Una persona més" @click.prevent=${() => onChange(servings + 1)}></a>
					</div>
				</div>
			</div>
		</div>
	</li>`;
