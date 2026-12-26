<!-- An element of its own: the look styles a link's ::after. -->
<span class="arc" aria-hidden="true"></span>

<style>
	.arc {
		pointer-events: none;
		position: absolute;
		inset: 0;
		border-radius: 50%;
		border: 2px solid transparent;
		border-top-color: var(--f7-theme-color);
		animation: turn 1s linear infinite;
	}

	@keyframes turn {
		to {
			transform: rotate(1turn);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.arc {
			animation: none;
		}
	}
</style>
