package main

import (
	"bytes"
	"compress/gzip"
	"context"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"

	"github.com/kellegous/poop"
)

const input = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"

type Flags struct {
	Src      string
	Dst      string
	Renderer string
}

func (f *Flags) Register(fs *flag.FlagSet) {
	fs.StringVar(&f.Src, "src", "fonts", "source directory containing .tdf font files")
	fs.StringVar(&f.Dst, "dst", "testdata/golden", "destination directory for generated test data")
	fs.StringVar(&f.Renderer, "renderer", "c-impl/tdfiglet", "path to the C tdfiglet executable")
}

type fixture struct {
	Font     string `json:"font"`
	Input    string `json:"input"`
	Expected []byte `json:"expected"`
}

func main() {
	if err := run(context.Background()); err != nil {
		poop.HitFan(err)
	}
}

func run(ctx context.Context) error {
	var flags Flags
	flags.Register(flag.CommandLine)
	flag.Parse()

	renderer, err := exec.LookPath(flags.Renderer)
	if err != nil {
		return poop.Chain(fmt.Errorf("find C renderer: %w", err))
	}

	src, err := filepath.Abs(flags.Src)
	if err != nil {
		return poop.Chain(err)
	}

	entries, err := os.ReadDir(src)
	if err != nil {
		return poop.Chain(err)
	}

	var fonts []string
	for _, entry := range entries {
		if !entry.IsDir() && filepath.Ext(entry.Name()) == ".tdf" {
			fonts = append(fonts, entry.Name())
		}
	}

	if len(fonts) == 0 {
		return poop.Newf("no .tdf files in %q", flags.Src)
	}

	if err := os.MkdirAll(flags.Dst, 0o755); err != nil {
		return poop.Chain(err)
	}

	var compressed bytes.Buffer
	zw := gzip.NewWriter(&compressed)
	for _, font := range fonts {
		compressed.Reset()
		zw.Reset(&compressed)

		cmd := exec.CommandContext(
			ctx,
			renderer,
			"-f",
			filepath.Join(src, font),
			"-c",
			"a",
			"-e",
			"u",
			input)
		var stderr bytes.Buffer
		cmd.Stderr = &stderr
		out, err := cmd.Output()
		if err != nil {
			return poop.ChainWithf(err, "%s: %s", font, stderr.String())
		}

		// Match the normalization in the C comparison test.
		out = bytes.TrimRight(bytes.TrimPrefix(out, []byte("\n")), "\n")
		if _, err := zw.Write(out); err != nil {
			return poop.ChainWith(err, font)
		}

		if err := zw.Close(); err != nil {
			return poop.ChainWith(err, font)
		}

		w, err := os.Create(filepath.Join(
			flags.Dst,
			strings.TrimSuffix(font, ".tdf")+".json"))
		if err != nil {
			return poop.ChainWith(err, font)
		}

		if err := json.NewEncoder(w).Encode(
			fixture{
				Font:     font,
				Input:    input,
				Expected: compressed.Bytes(),
			},
		); err != nil {
			_ = w.Close()
			return poop.ChainWith(err, font)
		}
		if err := w.Close(); err != nil {
			return poop.ChainWith(err, font)
		}
	}
	return nil
}
