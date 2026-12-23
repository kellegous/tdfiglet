.PHONY: readme test lint fmt validate

readme:
	go run github.com/kellegous/go-make-examples@latest README.md

test:
	go test -race ./...

lint:
	go tool golangci-lint run ./...

fmt:
	go tool goimports --local "$$(go list -m)" -w .

validate: test lint fmt
