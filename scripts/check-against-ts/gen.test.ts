import * as fs from "fs";
import * as path from "path";
import { buildSchema } from "graphql";
import { generateJDTFromSchema, generateJDTMinFromSchema } from "../src/index";

const dir = process.env.FIXTURES as string;
const sdl = (n: string) => buildSchema(fs.readFileSync(path.join(dir, `${n}.graphql`), "utf8"));

const fullResolver = (_n: string, type: any) =>
  (type.toString() === "GQLTDate" || type.toString() === "DateTime") ? "timestamp" as any : undefined;
const minResolver = (_n: string, type: any) =>
  (type.toString() === "GQLTDate" || type.toString() === "DateTime") ? "tz" as any : undefined;

const cases: [string, () => any][] = [];
for (const name of ["demo", "custom", "relay", "required_input", "edge_cases"]) {
  cases.push([`${name}.full`, () => generateJDTFromSchema(sdl(name))]);
  cases.push([`${name}.min`, () => generateJDTMinFromSchema(sdl(name))]);
}
for (const name of ["custom", "edge_cases"]) {
  cases.push([`${name}.full.resolver`, () => generateJDTFromSchema(sdl(name), { customScalarResolver: fullResolver })]);
  cases.push([`${name}.min.resolver`, () => generateJDTMinFromSchema(sdl(name), { customScalarResolver: minResolver })]);
}
cases.push(["relay.full.post", () => generateJDTFromSchema(sdl("relay"), {
  scalarPostProcessor: (typeDef: any, name) => {
    if (name === "parentId" && typeDef.metadata) {
      typeDef.metadata = { ...typeDef.metadata, name: "parent" };
    }
    return typeDef;
  },
})]);
cases.push(["relay.min.post", () => generateJDTMinFromSchema(sdl("relay"), {
  scalarPostProcessor: (typeDef: any, name) => {
    if (name === "parentId" && typeDef.md) {
      typeDef.md = { ...typeDef.md, n: "parent" };
    }
    return typeDef;
  },
})]);
// replacement objects, currentObject and isScalarType
cases.push(["edge_cases.full.post", () => generateJDTFromSchema(sdl("edge_cases"), {
  scalarPostProcessor: (typeDef: any, name, _type, currentObject, isScalar) => {
    if (isScalar && name === "id") {
      return { ...typeDef, metadata: { ...(typeDef.metadata || {}), owner: currentObject.data.name, kind: currentObject.type } };
    }
    return undefined;
  },
})]);
cases.push(["edge_cases.min.post", () => generateJDTMinFromSchema(sdl("edge_cases"), {
  scalarPostProcessor: (typeDef: any, name, _type, currentObject, isScalar) => {
    if (isScalar && name === "id") {
      return { ...typeDef, md: { ...(typeDef.md || {}), owner: currentObject.data.name, kind: currentObject.type } };
    }
    return undefined;
  },
})]);

test("generate fixtures", () => {
  for (const [name, fn] of cases) {
    fs.writeFileSync(path.join(dir, `${name}.json`), JSON.stringify(fn()) + "\n");
  }
});
