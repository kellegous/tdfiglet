.PHONY: readme

readme:
	go run github.com/kellegous/go-make-examples@latest README.md

test:
	go test ./...
