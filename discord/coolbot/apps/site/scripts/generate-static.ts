import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { createSearchAPI } from 'fumadocs-core/search/server';

const root = process.cwd();
const docsDirectory = path.join(root, 'content/docs');
const publicDirectory = path.join(root, 'public');
const generatedDocsDirectory = path.join(publicDirectory, 'docs');

type Document = {
  title: string;
  description: string;
  content: string;
  url: string;
  relativePath: string;
};

async function findMdxFiles(directory: string): Promise<string[]> {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = await Promise.all(entries.map((entry) => {
    const entryPath = path.join(directory, entry.name);
    return entry.isDirectory() ? findMdxFiles(entryPath) : [entryPath];
  }));

  return files.flat().filter((file) => file.endsWith('.mdx'));
}

function readFrontmatter(source: string) {
  const match = source.match(/^---\n([\s\S]*?)\n---\n?/);
  const frontmatter = match?.[1] ?? '';
  const get = (key: string) => frontmatter.match(new RegExp(`^${key}:\\s*["']?(.+?)["']?$`, 'm'))?.[1]?.trim() ?? '';

  return {
    title: get('title'),
    description: get('description'),
    body: match ? source.slice(match[0].length) : source,
  };
}

function routeFromPath(relativePath: string) {
  const withoutExtension = relativePath.replace(/\.mdx$/, '');
  return withoutExtension === 'index' ? '/docs' : `/docs/${withoutExtension}`;
}

async function loadDocuments(): Promise<Document[]> {
  const files = await findMdxFiles(docsDirectory);

  return Promise.all(files.map(async (file) => {
    const relativePath = path.relative(docsDirectory, file).split(path.sep).join('/');
    const source = await readFile(file, 'utf8');
    const { title, description, body } = readFrontmatter(source);

    return {
      title,
      description,
      content: body,
      url: routeFromPath(relativePath),
      relativePath,
    };
  }));
}

async function generate() {
  const documents = await loadDocuments();
  const search = createSearchAPI('simple', {
    language: 'english',
    indexes: documents.map(({ title, description, content, url }) => ({
      title,
      description,
      content,
      url,
    })),
  });
  const searchResponse = await search.staticGET();

  await rm(generatedDocsDirectory, { recursive: true, force: true });
  await mkdir(path.join(publicDirectory, 'api'), { recursive: true });
  await writeFile(path.join(publicDirectory, 'api/search'), await searchResponse.text());

  const llms = documents.map((document) => `# ${document.title} (${document.url})\n\n${document.content}`);
  const llmsIndex = [
    '# Coolbot Documentation',
    '',
    ...documents.map((document) => `- [${document.title}](${document.url}): ${document.description}`),
  ].join('\n');
  await writeFile(path.join(publicDirectory, 'llms.txt'), llmsIndex);
  await writeFile(path.join(publicDirectory, 'llms-full.txt'), llms.join('\n\n'));

  await Promise.all(documents.map(async (document) => {
    const markdownPath = document.relativePath.replace(/\.mdx$/, '.md');
    const destination = path.join(generatedDocsDirectory, markdownPath);
    await mkdir(path.dirname(destination), { recursive: true });
    await writeFile(destination, `# ${document.title}\n\n${document.content}`);
  }));
}

await generate();
