package main

import (
	"fmt"
	"os"
	"os/exec"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

const manifestPath = "rust/Cargo.toml"

var (
	versionPattern         = regexp.MustCompile(`^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`)
	manifestVersionPattern = regexp.MustCompile(`(?m)^version[ \t]*=[ \t]*"([^"]+)"`)
)

type version [3]uint64

func parseVersion(value string) (version, error) {
	var v version
	parts := versionPattern.FindStringSubmatch(value)
	if parts == nil {
		return v, fmt.Errorf("invalid version %q, expected x.y.z", value)
	}
	for i, part := range parts[1:] {
		n, err := strconv.ParseUint(part, 10, 64)
		if err != nil {
			return v, fmt.Errorf("invalid version %q: %w", value, err)
		}
		v[i] = n
	}
	return v, nil
}

func (v version) String() string {
	return fmt.Sprintf("%d.%d.%d", v[0], v[1], v[2])
}

func nextVersion(arg string, current version) (version, error) {
	var index int
	switch arg {
	case "major":
		index = 0
	case "minor":
		index = 1
	case "patch":
		index = 2
	default:
		return parseVersion(strings.TrimPrefix(arg, "v"))
	}
	current[index]++
	if current[index] == 0 {
		return version{}, fmt.Errorf("version overflow")
	}
	clear(current[index+1:])
	return current, nil
}

func output(name string, args ...string) (string, error) {
	cmd := exec.Command(name, args...)
	cmd.Stderr = os.Stderr
	data, err := cmd.Output()
	if err != nil {
		return "", fmt.Errorf("%s %s: %w", name, strings.Join(args, " "), err)
	}
	return strings.TrimSpace(string(data)), nil
}

func runCommand(name string, args ...string) error {
	cmd := exec.Command(name, args...)
	cmd.Stdin = os.Stdin
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s %s: %w", name, strings.Join(args, " "), err)
	}
	return nil
}

func run(arg string) error {
	root, err := output("git", "rev-parse", "--show-toplevel")
	if err != nil {
		return err
	}
	if err := os.Chdir(root); err != nil {
		return err
	}

	status, err := output("git", "status", "--porcelain")
	if err != nil {
		return err
	}
	if status != "" {
		return fmt.Errorf("working tree must be clean")
	}

	branch, err := output("git", "branch", "--show-current")
	if err != nil {
		return err
	}
	if branch == "" {
		return fmt.Errorf("check out a branch before creating a release")
	}

	manifest, err := os.ReadFile(manifestPath)
	if err != nil {
		return err
	}
	matches := manifestVersionPattern.FindAllSubmatchIndex(manifest, -1)
	if len(matches) != 1 {
		return fmt.Errorf("expected one version declaration in %s", manifestPath)
	}
	start, end := matches[0][2], matches[0][3]
	current, err := parseVersion(string(manifest[start:end]))
	if err != nil {
		return err
	}

	tags, err := output("git", "tag", "--list")
	if err != nil {
		return err
	}
	for _, tag := range strings.Split(tags, "\n") {
		if !strings.HasPrefix(tag, "v") {
			continue
		}
		v, err := parseVersion(tag[1:])
		if err == nil && slices.Compare(v[:], current[:]) > 0 {
			current = v
		}
	}

	next, err := nextVersion(arg, current)
	if err != nil {
		return err
	}
	tag := "v" + next.String()
	if slices.Contains(strings.Split(tags, "\n"), tag) {
		return fmt.Errorf("tag %s already exists", tag)
	}

	updated := string(manifest[:start]) + next.String() + string(manifest[end:])
	if err := os.WriteFile(manifestPath, []byte(updated), 0o644); err != nil {
		return err
	}

	if err := runCommand("go", "test", "./..."); err != nil {
		return err
	}
	if err := runCommand("cargo", "test", "--manifest-path", manifestPath); err != nil {
		return err
	}
	if err := runCommand("git", "add", manifestPath, "rust/Cargo.lock"); err != nil {
		return err
	}
	changes, err := output("git", "diff", "--cached", "--name-only")
	if err != nil {
		return err
	}
	message := "Release " + tag
	if changes != "" {
		if err := runCommand("git", "commit", "-m", message); err != nil {
			return err
		}
	}
	if err := runCommand("git", "tag", "-a", tag, "-m", message); err != nil {
		return err
	}
	fmt.Printf("Created %s\n", tag)
	fmt.Println("\nRun these commands to publish the release:")
	fmt.Printf("  git push --atomic origin '%s' %s\n", strings.ReplaceAll(branch, "'", "'\\''"), tag)
	fmt.Println("  cargo publish --manifest-path rust/Cargo.toml")
	return nil
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "Usage: go run ./etc/make-release <x.y.z|major|minor|patch>")
		os.Exit(1)
	}
	if err := run(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
