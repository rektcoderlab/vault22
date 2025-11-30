.PHONY: build test clean install help

# Default target
help:
	@echo "Available targets:"
	@echo "  make build    - Build the Anchor program"
	@echo "  make test     - Run tests"
	@echo "  make clean    - Clean build artifacts"
	@echo "  make install  - Install dependencies"

# Build the program
build:
	anchor build

# Run tests
test:
	anchor test --arch sbf

# Clean build artifacts
clean:
	anchor clean
	rm -rf target/
	rm -rf node_modules/

# Install dependencies
install:
	yarn install
