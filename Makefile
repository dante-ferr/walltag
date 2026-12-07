.PHONY: dev

# Build and run the debug binary. Pass flags with ARGS, e.g. make dev ARGS=--restore
dev:
	cargo run -- $(ARGS)
